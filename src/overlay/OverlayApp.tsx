import {resolveObjectData} from "../engine/objectData";
import { meshRenderBackend } from "../render/mesh";
import { useEffect, useMemo, useRef, useState } from "react";
import { DEFAULT_OVERLAY, type RigPreset } from "../types";
import { drawRig, SpriteAssets, viewTransform } from "../render/rigCanvas";
import { applyColors } from "../render/color";
import { clearNormalSources, createCollector, disposeLighting, resetCollector, retainLightingSources } from "../render/lighting";
import { MediaAssets, MaskMedia } from "../render/media";
import {
  assetFailure, assetIdsOfPreset, assetMissing, assetOwnersOfPreset,
  ensureAssetsOfPreset, onAssetsChanged, retainAssetUrls, unresolvedAssetIds,
} from "../engine/assets";
import { createOverlayBus } from "./bus";
import { OverlayClient, type OverlayClientSnapshot } from "./client";
import { overlayBackground, scenePreset } from "./protocol";
import { isTauri, overlayBridgeUrl, overlaySize } from "./window";
import { createOnDemandLoop } from "../engine/frameSignal";

function transportOptions(params: URLSearchParams, bridgeUrl: string | null) {
  const transport = params.get("transport");
  return {
    broadcast: transport !== "ws" && transport !== "tauri",
    tauri: transport !== "ws" && transport !== "broadcast",
    websocket: transport !== "tauri" && transport !== "broadcast" && !!bridgeUrl,
    bridgeUrl,
  };
}

const STATUS_LABEL: Record<OverlayClientSnapshot["status"], string> = {
  connecting: "Подключение…",
  waiting: "Ожидание кадров",
  live: "В эфире",
  stale: "Редактор не отвечает",
};

/**
 * OBS overlay: a transparent, chrome-free window that only draws the latest
 * prepared frames from the editor's runtime. It has no UI unless `?guide=1`.
 */
export function OverlayApp() {
  const params = useMemo(() => new URLSearchParams(window.location.search), []);
  const guide = params.get("guide") === "1";
  // Окно захвата — та же отрисовка, но непрозрачная и без служебных подсказок.
  const capture = params.get("capture") === "1";
  const canvas = useRef<HTMLCanvasElement>(null);
  const clientRef = useRef<OverlayClient | null>(null);
  const presetRef = useRef<RigPreset | null>(null);
  const assets = useRef(new SpriteAssets());
  const mediaAssets = useRef(new MediaAssets());
  /** Свет и нормали кадра: объём считается и в оверлее. */
  const lighting = createCollector();
  /** Видео-маски: маской бывает фильм, и тогда «окно» живёт вместе с ним. */
  const maskMedia = useRef(new MaskMedia());
  /**
   * Планировщик отрисовки. Цикла нет: холст перерисовывается только когда есть
   * новый кадр или изменились настройки, поэтому неподвижный риг не грузит
   * процессор (постоянный rAF заставлял WebView собирать кадр 60 раз в секунду).
   */
  const loop = useRef<{ request: () => void; stop: () => void } | null>(null);
  const markDirty = () => loop.current?.request();
  const [snapshot, setSnapshot] = useState<OverlayClientSnapshot | null>(null);
  const [assetRevision, setAssetRevision] = useState(0);
  const [fps, setFps] = useState(0);
  /**
   * Сколько миллисекунд занимает отрисовка кадра. Это цена самого оверлея:
   * если она сравнима с периодом кадров, отстаёт рисование, а не передача, и
   * крутить надо разрешение, а не транспорт.
   */
  const [renderMs, setRenderMs] = useState(0);
  const [meshBackend,setMeshBackend]=useState("меши не отрисовывались");
  const [preparedByHost,setPreparedByHost]=useState(false);

  useEffect(() => {
    let disposed = false;
    let client: OverlayClient | null = null;
    void (async () => {
      // Страница из окна приложения не угадывает адрес релея: он у встроенного
      // сервера приложения. В браузере и в источнике OBS адрес выводится из
      // `location` — там мост живёт на том же хосте.
      const bridge = await overlayBridgeUrl(params.toString());
      if (disposed) return;
      const bus = await createOverlayBus(transportOptions(params, bridge));
      if (disposed) { bus.close(); return; }
      client = new OverlayClient(bus, {});
      clientRef.current = client;
      client.subscribe(() => setSnapshot(client!.snapshot()));
      // Кадры приходят чаще, чем меняется состояние, и React на них не нужен:
      // каждый кадр только будит отрисовку холста (через ref — планировщик
      // создаётся отдельным эффектом и может пересоздаваться).
      client.subscribeFrames(() => loop.current?.request());
      client.start();
      setSnapshot(client.snapshot());
    })();
    const onUnload = () => client?.dispose();
    window.addEventListener("beforeunload", onUnload);
    return () => {
      disposed = true;
      window.removeEventListener("beforeunload", onUnload);
      clientRef.current = null;
      client?.dispose();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const preset = useMemo(() => {
    if (!snapshot?.scene) return null;
    return scenePreset(snapshot.scene, snapshot.bases, snapshot.config ?? DEFAULT_OVERLAY);
  }, [snapshot?.scene, snapshot?.bases, snapshot?.config]);
  presetRef.current = preset;

  const config = snapshot?.config ?? null;
  // Фон общий с оверлеем: прозрачность сохраняется, альфа уходит в запись.
  const { mode: background, color: backgroundColor } = overlayBackground(config, { capture, native: isTauri() });

  useEffect(() => {
    // OBS Browser Source имеет отдельный origin и получает ссылки через
    // WebSocket, а нативное окно читает собственное хранилище webview.
    const ids = preset ? assetIdsOfPreset(preset) : [];
    retainAssetUrls(ids);
    if (preset) {
      retainLightingSources(preset);
      ensureAssetsOfPreset(preset);
    } else {
      clearNormalSources();
    }
    assets.current.sync(preset?.objects ?? []);
    markDirty();
  }, [preset]);

  useEffect(() => onAssetsChanged(() => {
    if (presetRef.current) {
      retainLightingSources(presetRef.current);
      assets.current.sync(presetRef.current.objects);
    }
    setAssetRevision((revision) => revision + 1);
    loop.current?.request();
  }), []);

  /**
   * Файл, которого нет в локальном хранилище, оверлей просит у редактора.
   *
   * Так работает источник браузера в OBS: страница приходит со встроенного
   * сервера приложения, это другой origin, и IndexedDB редактора ей не видна.
   * Список запросов сбрасывается на новой версии сцены, чтобы потерянный
   * ответ можно было запросить заново.
   */
  const requestedAssets = useRef(new Set<string>());
  const sceneVersion = snapshot?.scene?.version ?? 0;
  useEffect(() => { requestedAssets.current.clear(); }, [sceneVersion]);
  useEffect(() => {
    if (!preset) return;
    for (const id of unresolvedAssetIds(assetIdsOfPreset(preset))) {
      if (requestedAssets.current.has(id)) continue;
      requestedAssets.current.add(id);
      clientRef.current?.requestAsset(id);
    }
  }, [preset, sceneVersion]);

  useEffect(() => assets.current.onChange(() => markDirty()), []);
  useEffect(() => () => {
    assets.current.dispose();
    disposeLighting();
  }, []);

  useEffect(() => {
    if (!isTauri() || capture) return;
    let disposed = false;
    let unlisten: (() => void) | undefined;
    let resizeTimer: number | null = null;
    void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
      if (disposed) return;
      const currentWindow = getCurrentWindow();
      await currentWindow.setIgnoreCursorEvents(snapshot?.windowControl ? false : (config?.clickThrough ?? true));
      await currentWindow.setResizable(Boolean(snapshot?.windowControl));
      unlisten = await currentWindow.onResized(() => {
        if (resizeTimer !== null) window.clearTimeout(resizeTimer);
        resizeTimer = window.setTimeout(() => {
          resizeTimer = null;
          const latest = clientRef.current?.snapshot();
          if (!latest?.windowControl) return;
          const expected = latest.config ? overlaySize(latest.config, latest.scene?.canvas) : null;
          if (expected?.width === window.innerWidth && expected.height === window.innerHeight) return;
          clientRef.current?.reportWindowSize(window.innerWidth, window.innerHeight);
        }, 120);
      });
    }).catch(() => {});
    return () => {
      disposed = true;
      if (resizeTimer !== null) window.clearTimeout(resizeTimer);
      unlisten?.();
    };
  }, [capture, snapshot?.windowControl, config?.clickThrough]);

  useEffect(() => {
    document.title = capture
      ? `YappyTuberPlus — окно захвата${snapshot?.scene ? ` · ${snapshot.scene.name}` : ""}`
      : snapshot?.scene ? `${snapshot.scene.name} — оверлей` : "YappyTuberPlus — оверлей";
    document.body.classList.toggle("overlay-guide", guide);
    document.body.classList.toggle("overlay-capture", capture);
  }, [capture, guide, snapshot?.scene, background]);

  useEffect(() => {
    let lastSeq = -1;
    let frames = 0;
    /** Сумма и число отрисовок за окно: по ним считается среднее время кадра. */
    let drawnMs = 0;
    let drawnCount = 0;
    let windowStart = performance.now();

    /**
     * Отрисовка по требованию. Постоянный rAF здесь не нужен: пустой, но вечный
     * цикл заставляет WebView собирать композитный кадр 60 раз в секунду даже
     * при неподвижном риге — на прозрачном окне это чистый расход процессора.
     * Кадр рисуется только по новому кадру от редактора или по правке настроек.
     */
    const render = () => {
      const element = canvas.current;
      if (!element) return;
      const client = clientRef.current;
      const frame = client?.frame ?? null;
      const colors = client?.colors ?? null;
      const current = presetRef.current;
      const sequence = frame?.seq ?? -1;
      if (sequence !== lastSeq) {
        if (sequence > lastSeq && lastSeq >= 0) frames += 1;
        lastSeq = sequence;
      }
      const width = window.innerWidth;
      const height = window.innerHeight;
      const dpr = Math.min(window.devicePixelRatio || 1, 2);
      const pixelWidth = Math.max(1, Math.round(width * dpr));
      const pixelHeight = Math.max(1, Math.round(height * dpr));
      if (element.width !== pixelWidth || element.height !== pixelHeight) {
        element.width = pixelWidth;
        element.height = pixelHeight;
      }
      const ctx = element.getContext("2d");
      if (!ctx) return;
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.clearRect(0, 0, width, height);
      if (background === "color" || background === "chroma") {
        ctx.fillStyle = backgroundColor || "#000";
        ctx.fillRect(0, 0, width, height);
      } else if (guide) {
        drawChecker(ctx, width, height);
      }
      if (!current) return;
      const transform = viewTransform(current.overlay.scaleMode, current.canvas, width, height);
      const drawStart = performance.now();
      ctx.save();
      ctx.translate(transform.offsetX, transform.offsetY);
      ctx.scale(transform.scaleX, transform.scaleY);
      const resolved=resolveObjectData(current,frame);
      mediaAssets.current.sync(resolved, frame);
      maskMedia.current.sync(current.objects.flatMap((object) => (
        object.mask?.kind === "file" && object.mask.file ? [object.mask.file] : []
      )));
      resetCollector(lighting);
      // Цвета из модулей приходят рядом с кадром: ядро их не считает. Нет
      // цветов — у объектов остаются свои, как и было.
      const colored = colors ? applyColors(resolved, colors) : resolved;
      drawRig(ctx, colored, frame, assets.current, {
        media: mediaAssets.current, maskMedia: maskMedia.current, lighting,
        environment: colored.environment,
        preparedMeshes:client?.meshes,
        drawOrder:frame?.order,
      });
      ctx.restore();
      if (guide) {
        ctx.save();
        ctx.strokeStyle = "#82d5c1aa";
        ctx.lineWidth = 1;
        ctx.setLineDash([6, 5]);
        ctx.strokeRect(transform.offsetX + 0.5, transform.offsetY + 0.5, current.canvas.width * transform.scaleX, current.canvas.height * transform.scaleY);
        ctx.restore();
      }

      // Видео меняется само: пока оно играет, просим следующий кадр.
      if (mediaAssets.current.active() || maskMedia.current.active()) loop.current?.request();

      const now = performance.now();
      drawnMs += now - drawStart;
      drawnCount += 1;
      if (guide && now - windowStart >= 1000) {
        setFps(Math.round(frames * 1000 / (now - windowStart)));
        setMeshBackend(meshRenderBackend());setPreparedByHost(client?.meshes!==undefined);
        setRenderMs(drawnCount ? Math.round((drawnMs / drawnCount) * 10) / 10 : 0);
        frames = 0;
        drawnMs = 0;
        drawnCount = 0;
        windowStart = now;
      }
    };

    const scheduler = createOnDemandLoop(render);
    loop.current = scheduler;
    // Подписка на кадры живёт в эффекте клиента (он один на всё окно) и будит
    // именно текущий планировщик. Здесь — только размер окна: он меняется
    // редко, но без перерисовки холст остался бы растянутым.
    const onResize = () => scheduler.request();
    window.addEventListener("resize", onResize);
    scheduler.request();
    return () => {
      window.removeEventListener("resize", onResize);
      scheduler.stop();
      mediaAssets.current.dispose();
      maskMedia.current.dispose();
      if (loop.current === scheduler) loop.current = null;
    };
  }, [guide, background, backgroundColor]);

  const missingAssetInfo = useMemo(() => {
    if (!preset) return { ids: [] as string[], owners: [] as string[], reasons: [] as string[] };
    const ids = [...assetIdsOfPreset(preset)].filter((id) => assetMissing(`asset:${id}`));
    const ownerMap = assetOwnersOfPreset(preset);
    const owners = [...new Set(ids.flatMap((id) => ownerMap.get(id) ?? []))];
    const reasons = ids.map((id) => assetFailure(`asset:${id}`)).filter((reason): reason is string => !!reason);
    return { ids, owners, reasons };
  }, [preset, assetRevision]);
  const missingAssets = missingAssetInfo.ids.length;
  const assetDiagnostic = missingAssetInfo.reasons[0] ?? null;
  const missingOwnerLabel = missingAssetInfo.owners.slice(0, 3).join(", ");
  const missingOwnerOverflow = Math.max(0, missingAssetInfo.owners.length - 3);

  return (
    <div className={`overlay-root ${guide ? "guide" : ""} ${capture ? "capture" : ""}`}>
      <canvas ref={canvas} className="overlay-canvas" />
      {!capture && isTauri() && snapshot?.windowControl && (
        <div className="native-overlay-controls" role="toolbar" aria-label="Управление окном оверлея">
          <button type="button" title="Переместить окно" onPointerDown={(event) => {
            event.preventDefault();
            void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().startDragging());
          }}>Переместить</button>
          <button type="button" title="Изменить размер окна" onPointerDown={(event) => {
            event.preventDefault();
            void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().startResizeDragging("SouthEast"));
          }} className="native-overlay-resize">Размер</button>
          <button type="button" title="Закрыть окно оверлея" onClick={() => {
            void import("@tauri-apps/api/window").then(({ getCurrentWindow }) => getCurrentWindow().close());
          }}>×</button>
        </div>
      )}
      {capture && isTauri() && (
        <div className="capture-bar" data-tauri-drag-region>
          <span data-tauri-drag-region>YappyTuberPlus · окно захвата</span>
          <button
            type="button"
            title="Закрыть окно захвата"
            onClick={() => { void import("@tauri-apps/api/window").then((api) => api.getCurrentWindow().close()); }}
          >×</button>
        </div>
      )}
      {capture && snapshot?.status !== "live" && (
        <div className="capture-waiting">
          <b>Ожидание кадров</b>
          <span>Откройте её в Rig Studio: окно захвата получает кадры от редактора.</span>
        </div>
      )}
      {guide && (
        <div className="overlay-hud">
          <div className={`overlay-pill ${snapshot?.status || "connecting"}`}>
            <span className="overlay-dot" />
            <b>{STATUS_LABEL[snapshot?.status || "connecting"]}</b>
            <span>{snapshot?.host ? `${snapshot.host} · ` : ""}#{snapshot?.scene?.version ?? 0}</span>
          </div>
          <div className="overlay-meta">
            <span>{snapshot?.scene ? `${snapshot.scene.canvas.width} × ${snapshot.scene.canvas.height}` : "нет сцены"}</span>
            <span>{fps} FPS рендера</span>
            <span>{preparedByHost?"Геометрия от редактора":"Локальный расчёт геометрии (старый хост)"}</span>
            <span>{meshBackend}</span>
            <span title="Среднее время отрисовки одного кадра: цена самого оверлея">{renderMs} мс на кадр</span>
            <span>{snapshot?.config?.scaleMode ?? "contain"}</span>
            <span>транспорт: {snapshot?.transport || "…"}</span>
            <span>{snapshot?.frameCount ?? 0} кадров</span>
            {/* Пропущенные кадры — не ошибка, а признак загруженной линии: транспорт
                выбрасывает устаревшие кадры, чтобы оверлей не отставал навсегда. */}
            <span title="Кадры, которые не дошли: транспорт оставил свежий кадр вместо устаревших">
              пропущено {snapshot?.skipped ?? 0}
            </span>
            {/* Возраст последнего кадра: если он растёт и не падает, линия
                встала; если он стабилен, а картинка рваная — не успевает OBS. */}
            {(snapshot?.frameAgeMs ?? -1) >= 0 && (
              <span title="Сколько прошло с последнего принятого кадра">
                последний кадр: {snapshot?.frameAgeMs} мс назад
              </span>
            )}
            {/* Невидимый слой чаще всего — картинка, которую оверлей ещё не
                получил: байты лежат в хранилище редактора, а у страницы в OBS
                своё хранилище. Строка говорит об этом прямо, вместо того чтобы
                оставлять пустое место в эфире. */}
            {missingAssets > 0 && (
              <span
                className="overlay-missing"
                title={`${missingAssetInfo.owners.join(", ") || missingAssetInfo.ids.join(", ")}\n${missingAssetInfo.reasons.join("\n")}`}
              >
                файлов не получено: {missingAssets}
                {missingOwnerLabel ? ` · ${missingOwnerLabel}${missingOwnerOverflow ? ` и ещё ${missingOwnerOverflow}` : ""}` : ""}
                {assetDiagnostic ? ` · ${assetDiagnostic}` : ""}
              </span>
            )}
          </div>
          {!snapshot?.scene && (
            <div className="overlay-hint">
              <b>Оверлей ждёт редактор</b>
              <span>Откройте Rig Studio и нажмите «Открыть оверлей» в диалоге оверлея.</span>
            </div>
          )}
        </div>
      )}
    </div>
  );
}

function drawChecker(ctx: CanvasRenderingContext2D, width: number, height: number) {
  const size = 24;
  ctx.save();
  ctx.fillStyle = "#15181c";
  ctx.fillRect(0, 0, width, height);
  ctx.fillStyle = "#1b1f24";
  for (let y = 0; y < height; y += size) {
    for (let x = (y / size) % 2 === 0 ? 0 : size; x < width; x += size * 2) {
      ctx.fillRect(x, y, Math.min(size, width - x), Math.min(size, height - y));
    }
  }
  ctx.restore();
}
