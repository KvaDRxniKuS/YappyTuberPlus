import {discoverAssistantModels} from './workspace/assistantDiscovery';
import {AssistantPanel,type AssistantChatAction} from './components/AssistantPanel';
import {readAssistantProject,emptyAssistantProject,createAssistantChat,renameAssistantChat,deleteAssistantChat,cancelAssistantTask} from './engine/assistantProject';
import {dockStressRunner} from './workspace/dockStressRunner';
import {readWorkspaceBeforeTest,completeWorkspaceTest} from './workspace/workspaceStressRecovery';
import {commandMatches,commandLabel} from './engine/commandBindings';
import {useScrollMotion} from './workspace/useScrollMotion';
import {ObjectTreePicker} from './components/ObjectTreePicker';
import {EditorCloseFlow,ExclusiveTask,saveEditorSnapshot} from "./engine/editorFileFlow";
import {useEditorPreferences} from "./workspace/useEditorPreferences";
import {EditorSettingsDialog} from "./components/EditorSettingsDialog";
import {PreviewOwnership} from './workspace/previewOwnership';
import {trackWorkspaceWindowPlacement} from './workspace/linkedWindow';
import {useEditorMedia} from './workspace/useEditorMedia';
import {useEditorSceneSample} from './workspace/useEditorSceneSample';
import {markSceneEdit} from './engine/sceneEditLineage';
import {cloneElement,type ReactElement} from 'react';
import {DockWorkspace,type DockApi} from './components/DockWorkspace';
import {dockLeaves,defaultWorkspace,readWorkspace,type Workspace,type PanelInstance} from './engine/workspace';
import {renameModuleConfigGlobal} from "./modules/configBindings";
import {bakeBaseGesture,setBaseBinding,clearChangedBaseBindings,clearEditedBaseBindings,clearChangedBases,type BaseBindableField} from "./engine/baseBindings";
import {synchronizePhysicsNames} from "./engine/physicsRename";
import {BrowserPresetAssetsDialog} from "./components/BrowserPresetAssetsDialog";
import {missingBrowserAssetIds} from "./engine/browserPresetAssets";
import {pasteArtMesh,type ArtMeshClip,type ArtMeshPasteScale} from "./engine/artMeshClipboard";
import {replaceArtMeshes,replaceArtObjectMesh,type ArtMeshReplacement} from "./engine/artMeshBatch";
import {editArtTopology,type ArtTopologyCommand} from "./engine/artMeshTopology";
import type {ArtDeformation,ArtOffsets} from "./engine/artDeformation";
import {countAppCommit} from "./engine/meter";
import { PerformanceTest } from "./components/PerformanceTest";
import { toolForCode } from "./engine/shortcuts";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import {
  Box, Check, ChevronDown, ChevronLeft, ChevronRight, FilePlus2, FolderOpen, RefreshCw,
  Gauge, HardDrive, ImagePlus, MonitorPlay, Pause, Play, Redo2, RotateCcw, Save, Square,
  TriangleAlert, Undo2, X,
} from "lucide-react";
import {
  coreVerdict, modulesMessage, outdatedMessage, versionLabel, versionShort, versionString, versionTitle,
} from "./version";
import { needsReason, needsReport } from "./engine/coreFeatures";
import {
  IncompatiblePresetError, presetCompatibility, type CompatibilityIssue, type CompatibilityReport,
} from "./engine/presetCheck";
import { buildCommitLabel, buildInfoLine, buildInfoMessage, loadBuildInfo, type BuildInfo } from "./engine/buildInfo";
import {
  applyUpdateApp, applyUpdateWithAgent, fetchUpdateManifest, installableUpdate, manifestBaseUrl, planUpdate, skipKey,
  skippedUpdate, skipUpdate, updateChannel,
  updateIssues, type UpdateChannel, type FilesDiff, type UpdateManifest, type UpdatePlanKind,
} from "./engine/update";
import { TreePanel } from "./components/TreePanel";
import { Scene, type SceneTool } from "./components/Scene";
import { Inspector } from "./components/Inspector";
import { RightPanel } from "./components/RightPanel";
import { OverlayDialog } from "./components/OverlayDialog";
import { ModuleApplyDialog } from "./components/ModuleApplyDialog";
import { FilesDialog } from "./components/FilesDialog";
import { PresetIncompatibleDialog } from "./components/PresetIncompatibleDialog";
import { UpdateDialog } from "./components/UpdateDialog";
import { createDemoPreset, createEmptyPreset, migrateDemoPreset } from "./data/demoPreset";
import {
  baseUpdates, groupSpot, isDescendant, makeGroup, makeLight, makeMedia, makeShape, makeSprite, makeText,
  normalizeModules, normalizeOverlay, normalizePreset, parentNewObject, setParent, setScriptValue,
  uniqueId,
} from "./engine/preset";
import { renameGlobalInObjects } from "./engine/rename";
import { adoptTrackerProfile, stripTrackerProfile } from "./modules/trackerProfile";
import { inspectFile } from "./engine/importFile";
import { parseMaskBlock, writeMaskBlock } from "./engine/maskScript";
import {
  assetIdsOfPreset,
  ensureAssetsOfPreset,
  ensureAssetsOfPresetSettled,
  externalizePreset,
  pruneAssets,
  retainAssetUrls,
} from "./engine/assets";
import { textChannel } from "./render/text";
import { createColorResolver } from "./render/color";
import { History, assistantSafeHistoryPreset, type HistorySnapshot } from "./engine/history";
import { rangeIds, selectionRoots, subtreeIds, toggleId } from "./engine/selection";
import { propagateBase, repivot, reorderNeighbor, reorderObjects, withBases } from "./engine/structure";
import { useRigEngine } from "./engine/useRigEngine";
import { appendSnippet } from "./engine/scripts";
import {
  attachPresetDisk,
  fileNameOf,
  isTauri,
  openPresetFile,
  savePreset,
  savePresetAs,
} from "./engine/presetFile";
import {
  applyCaptureWindow, applyOverlayWindow, closeCaptureWindow, closeOverlayWindow,
} from "./overlay/window";
import { useOverlayHost } from "./hooks/useOverlayHost";
import { WorkMeter } from "./components/WorkMeter";
import { ContextMenu, type ContextMenuItem } from "./components/ContextMenu";
import { useModuleInputs } from "./hooks/useModuleInputs";
import { useModuleLibrary } from "./hooks/useModuleLibrary";
import {
  DEFAULT_GUIDES, nextGuideMode, type BasePose, type GuideSettings, type EnvironmentSpec,
  type ModuleInstance, type RigObject, type RigFrame, type RigPreset, type Vec2,
} from "./types";
import { readStates, writeStates } from "./engine/states";
import type { StatePreview } from "./engine/states";

const PRESET_KEY = "yappytuberplus.preset.v2";
const GUIDES_KEY = "yappytuberplus.guides.v1";
/**
 * Последний файл пресета: по нему на старте подключается папка `<имя>.assets`.
 * В самом пресете лежат только ссылки, поэтому путь к папке надо помнить.
 */
const PRESET_PATH_KEY = "yappytuberplus.preset.path.v1";
/** Призраки скрытых объектов: привычка редактора, поэтому в профиле, а не в пресете. */
const GHOSTS_KEY = "yappytuberplus.ghosts.v1";

/** Как записывать изменение в историю: метка для подсказки и ключ склейки быстрых правок. */
interface CommitOptions { record?: boolean; label?: string; coalesce?: string }

/** Сообщение о сохранении: к нему добавляются объекты, чьи файлы потерялись. */
function withMissing(message: string, missing?: string[]): string {
  if (!missing?.length) return message;
  return `${message} · без файлов: ${missing.join(", ")}. Не нашлись ни в хранилище, ни в папке пресета — импортируйте их заново`;
}

function loadPreset(): RigPreset {
  try {
    const stored = localStorage.getItem(PRESET_KEY);
    if (stored) {
      const normalized = normalizePreset(JSON.parse(stored));
      // Presets saved before the closed mouth existed are migrated in place.
      // Адрес телефона, порты и эталон трекера из старого автосохранения
      // переезжают в профиль приложения: в риге им не место.
      if (normalized) return migrateDemoPreset(adoptTrackerProfile(normalized));
    }
  } catch { /* use demo */ }
  return createDemoPreset();
}

function loadGuides(): GuideSettings {
  try {
    const saved=JSON.parse(localStorage.getItem(GUIDES_KEY) || "{}");
    const valid=(value:unknown)=>value==='all'||value==='selected'||value==='none';
    return {showBounds:valid(saved.showBounds)?saved.showBounds:DEFAULT_GUIDES.showBounds,showPivots:valid(saved.showPivots)?saved.showPivots:DEFAULT_GUIDES.showPivots};
  } catch { return DEFAULT_GUIDES; }
}

export default function App() {
  useEffect(()=>{countAppCommit();});
 useScrollMotion();
  const [preferences,setPreferences,preferencesError]=useEditorPreferences();
  const [settingsOpen,setSettingsOpen]=useState(false);
  const [settingsTab,setSettingsTab]=useState<'save'|'motion'|'keys'>('save');
  useEffect(()=>{const open=()=>{setSettingsTab('keys');setSettingsOpen(true);};window.addEventListener('yappy-open-shortcuts',open);return()=>window.removeEventListener('yappy-open-shortcuts',open);},[]);
  const [closePrompt,setClosePrompt]=useState(false);
  const [fileError,setFileError]=useState<string|null>(null);
  const reportFileError=(reason:unknown)=>{const message=reason instanceof Error?reason.message:String(reason);if(message!=='Сохранение отменено')setFileError(old=>old===message?old:message);};
  const closeRequest=useRef<(finish:()=>void)=>Promise<void>>(async()=>{});
  const fileWrite=useRef(new ExclusiveTask<boolean>());
  const [preset, setPresetState] = useState<RigPreset>(loadPreset);
  const sceneMutationSource=useRef<string|null>(null);
  const setPreset=useCallback((next:RigPreset|((current:RigPreset)=>RigPreset))=>{const source=sceneMutationSource.current;setPresetState(current=>markSceneEdit(current,typeof next==='function'?next(current):next,source));},[]);
  const withSceneSource=(element:ReactElement,source:string)=>cloneElement(element,Object.fromEntries(Object.entries(element.props as Record<string,unknown>).map(([key,value])=>[key,typeof value==='function'?(...args:unknown[])=>{const before=sceneMutationSource.current;sceneMutationSource.current=source;try{return value(...args);}finally{sceneMutationSource.current=before;}}:value])));
  const [browserImport,setBrowserImport]=useState<{preset:RigPreset;fileName:string;report:CompatibilityReport;missing:string[]}|null>(null);
  useEffect(() => {
    const closeOutputs = () => {
      void Promise.all([closeOverlayWindow(), closeCaptureWindow()]);
    };
    window.addEventListener("beforeunload", closeOutputs);
    let unlisten: (() => void) | undefined;
    let disposed = false;
    if (isTauri()) {
      void import("@tauri-apps/api/window").then(async ({ getCurrentWindow }) => {
        if (disposed) return;
        const main = getCurrentWindow();
        // Do not recursively close the owner: request a flushed dirty-file decision,
        // then exit the process (destroy is only the fallback).
        const finish = () => {
          // Сначала команда выхода, потом уничтожение окна — и не наоборот:
          // `destroy()` снимает вебвью вместе с её JavaScript, и отправлять
          // команду после него уже некому. `app.exit(0)` завершает цикл событий
          // целиком (дочерние окна и зависшая страница оверлея его не держат),
          // поэтому в диспетчере задач ничего не остаётся. `destroy()` остаётся
          // запасным путём: на старой оболочке команды нет, а окно снять надо.
          void import("@tauri-apps/api/core")
            .then(({ invoke }) => invoke("app_exit"))
            .catch(() => {
              void main.destroy().catch(() => {});
            });
        };
        const stopListening = await main.onCloseRequested((event) => {
          event.preventDefault();
          void closeRequest.current(finish);
        });
        if (disposed) stopListening();
        else unlisten = stopListening;
      }).catch(() => {});
    }
    return () => {
      disposed = true;
      window.removeEventListener("beforeunload", closeOutputs);
      unlisten?.();
    };
  }, []);
  const [selection, setSelection] = useState<string[]>(() => (preset.objects[0] ? [preset.objects[0].id] : []));
  const [renameId, setRenameId] = useState<string | null>(null);
  const [historyVersion, setHistoryVersion] = useState(0);
  const [layout, setLayout] = useState<GuideSettings>(loadGuides);
  const [workspace,setWorkspace]=useState<Workspace>(()=>{try{return readWorkspaceBeforeTest()??readWorkspace(JSON.parse(localStorage.getItem('yappytuberplus.workspace.v1')??'null'));}catch{return defaultWorkspace();}});
  // Consume restart recovery only at owner startup, never while a test is active.
  useLayoutEffect(()=>{try{if(readWorkspaceBeforeTest())completeWorkspaceTest(workspace);}catch{}},[]);
  const dockApi=useRef<DockApi|null>(null);
  useEffect(()=>{let disposed=false,stop:(()=>void)|undefined;void trackWorkspaceWindowPlacement(e=>console.error('Window placement:',e)).then(cleanup=>{if(disposed)cleanup();else stop=cleanup;});return()=>{disposed=true;stop?.();};},[]);
  const pinnedObjects=useRef(new Map<string,RigObject>());
  // Persist before paint: an immediately reloaded/redocked view must not load an older tree.
  useLayoutEffect(()=>{try{localStorage.setItem('yappytuberplus.workspace.v1',JSON.stringify(workspace));}catch{}},[workspace]);
  const [paused, setPaused] = useState(false);
  const [projectGeneration,setProjectGeneration]=useState(0);
  const historyProjectId=useRef<string>(crypto.randomUUID());
  const [tool, setTool] = useState<SceneTool>("move");
  const [artSelectionTool,setArtSelectionTool]=useState<"move"|"marquee"|"lasso"|"brush">("move");
  /**
   * Перо: контур фигуры, который сейчас рисуется на сцене. Состояние живёт
   * здесь, потому что его видят двое — сцена (клики) и инспектор (кнопка).
   */
  const [pen, setPen] = useState<{ objectId: string; itemId: string } | null>(null);
  /**
   * Инструменты сцены.
   *
   * Деформация разделена на два: зона (T) и углы (R) — раньше обе ручки жили в
   * одном режиме, прямоугольники пересекались и приходилось прицеливаться.
   * Перо (N) выбирает контур само: иначе после нажатия клавиши клики по сцене
   * ничего не делали бы и инструмент выглядел бы сломанным.
   */
  const toolRef=useRef(tool);toolRef.current=tool;
  const chooseTool = useCallback((next: SceneTool) => {
    if (next === "pen" && presetRef.current.objects.find((item) => item.id === selectionRef.current.at(-1))?.kind !== "shape") return;
    if(next==="move"||next==="marquee"||next==="lasso"||next==="brush"){
      const active=toolRef.current;
      if(active==="deform"||active==="warp"||(active==="pen"&&next==="brush")){setArtSelectionTool(next);return;}
      setArtSelectionTool(next);
    }
    if(next==="pen")setArtSelectionTool("move");
    setTool((next==="deform"||next==="warp")&&toolRef.current===next?"move":next);
    // Ушли с пера — рисование закончилось: иначе клики продолжали бы ставить
    // точки в невидимом режиме.
    if (next !== "pen") { setPen(null); return; }
    const current = presetRef.current;
    const object = current.objects.find((item) => item.id === selectionRef.current.at(-1));
    const path = object?.kind === "shape" ? object.shape?.items.find((item) => item.kind === "path") : undefined;
    if (object && path) setPen({ objectId: object.id, itemId: path.id });
  }, []);

  /**
   * Перо включили из вкладки «Фигура»: инструмент переключается вместе с ним.
   * Без этого клики по сцене оставались «выделением» и выделяли чужой объект.
   */
  const startPen = useCallback((next: { objectId: string; itemId: string } | null) => {
    setPen(next);
    if (next) {setArtSelectionTool("move");setTool("pen");}
  }, []);
  const [showGrid, setShowGrid] = useState(true);
  /**
   * Скрытые объекты показывать призраками. Живёт в профиле приложения: это
   * привычка редактора, а не свойство сцены, — в пресет не пишется.
   */
  const [ghosts, setGhosts] = useState(() => {
    try { return localStorage.getItem(GHOSTS_KEY) !== "off"; } catch { return true; }
  });
  useEffect(() => {
    try { localStorage.setItem(GHOSTS_KEY, ghosts ? "on" : "off"); } catch { /* профиль недоступен */ }
  }, [ghosts]);

  /**
   * ПКМ в редакторе не открывает меню браузера: у приложения своё меню
   * (сцена, слои состояний), а у страницы здесь нет ни «назад», ни «сохранить».
   * Над полем ввода показываем самое нужное из браузерного — вырезать,
   * копировать, вставить, выделить всё, — иначе правка скрипта на ноутбуке
   * стала бы неудобной.
   */
  const [editMenu, setEditMenu] = useState<{
    x: number;
    y: number;
    field: HTMLInputElement | HTMLTextAreaElement;
  } | null>(null);

  useEffect(() => {
    const block = (event: MouseEvent) => {
      event.preventDefault();
      const target = event.target instanceof Element ? event.target : null;
      const field = target?.closest("input, textarea");
      if (
        field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement
      ) {
        if (field.disabled || field.readOnly) return;
        field.focus();
        setEditMenu({ x: event.clientX, y: event.clientY, field });
      }
    };
    document.addEventListener("contextmenu", block);
    return () => document.removeEventListener("contextmenu", block);
  }, []);

  /**
   * Остальные следы браузера: масштаб `Ctrl+±` и `Ctrl+колесо`, перезагрузка по
   * `F5`/`Ctrl+R`, поиск `Ctrl+F`, печать `Ctrl+P`. В редакторе у сцены свой
   * масштаб, а страница здесь — оболочка приложения, а не документ.
   */
  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const mod = event.ctrlKey || event.metaKey;
      // Смотрим на `code`, а не на `key`: в русской раскладке `Ctrl+R` даёт
      // `key === "к"`, и перезагрузка проходила мимо запрета.
      const reload = event.code === "F5" || (mod && event.code === "KeyR");
      const print = mod && event.code === "KeyP";
      const zoom = mod && [
        "Equal", "Minus", "Digit0", "NumpadAdd", "NumpadSubtract", "Numpad0",
      ].includes(event.code);
      // Поиск `Ctrl+F` оставлен браузеру: он безвреден и иногда удобен.
      if (reload || print || zoom) event.preventDefault();
    };
    const onWheel = (event: WheelEvent) => {
      if (event.ctrlKey) event.preventDefault();
    };
    const onDrag = (event: DragEvent) => {
      // Перетаскивание картинки из панели в окно — тоже браузерный жест.
      if (event.target instanceof HTMLImageElement) event.preventDefault();
    };
    window.addEventListener("keydown", onKey, true);
    window.addEventListener("wheel", onWheel, { passive: false });
    document.addEventListener("dragstart", onDrag);
    return () => {
      window.removeEventListener("keydown", onKey, true);
      window.removeEventListener("wheel", onWheel);
      document.removeEventListener("dragstart", onDrag);
    };
  }, []);
  const [overlayOpen, setOverlayOpen] = useState(false);
  /** Пресет, ждущий решения по модулям при открытии. */
  const [pending, setPending] = useState<{ preset: RigPreset; path: string | null } | null>(null);
  const [stopped, setStopped] = useState(false);
  const [presetPath, setPresetPath] = useState<string | null>(() => {
    try { return localStorage.getItem(PRESET_PATH_KEY); } catch { return null; }
  });
  const [savedAt, setSavedAt] = useState<string | null>(null);
  const [toast, setToast] = useState<string | null>(null);
  /** Несовместимый пресет: показываем списком, что именно не сойдётся. */
  const [incompatible, setIncompatible] = useState<
    { report: CompatibilityReport; fileName: string | null; opened: boolean } | null
  >(null);
  /** Паспорт собранной папки: `build.json` рядом с `index.html`. */
  const [buildInfo, setBuildInfo] = useState<BuildInfo | null>(null);
  /** Предложение обновления: версия, список расхождений и способ установки. */
  const [updateOffer, setUpdateOffer] = useState<
    {
      manifest: UpdateManifest; /** адрес паспорта: от него считается папка файлов */ base: string;
      /** `newer` — новая версия, `refresh` — та же версия, другие файлы. */
      kind: UpdatePlanKind; diff: FilesDiff;
      issues: CompatibilityIssue[]; channel: UpdateChannel;
    } | null
  >(null);
  const toastTimer = useRef<number | null>(null);
  const notify = useCallback((message: string, ms = 2600) => {
    setToast(message);
    if (toastTimer.current) window.clearTimeout(toastTimer.current);
    toastTimer.current = window.setTimeout(() => setToast(null), ms);
  }, []);
  const presetRef = useRef(preset);
  /**
   * Снимок пресета, который сейчас лежит в файле. Сравнение по ссылке, а не по
   * JSON: каждая правка создаёт новый объект, значит «есть несохранённое»
   * видно без сериализации на каждый кадр.
   */
  const savedPresetRef = useRef<RigPreset | null>(null);
  const library = useModuleLibrary();
  // В «Стопе» расстановка: живые входы не нужны, и микрофон не держим.
  const moduleSourceFrame=useRef<(()=>RigFrame|null)|null>(null);
  const moduleInputs = useModuleInputs(preset.modules, library.version, !stopped,moduleSourceFrame);
  /** «Пресет новее сборки», «ядро», «модули» — постоянные подсказки в статусе. */
  const presetOutdated = useMemo(() => outdatedMessage(preset.built), [preset.built]);
  const modulesNote = useMemo(() => modulesMessage(library.definitions), [library.definitions]);
  // Пресет нормализуется до того, как прочитана папка modules, поэтому поля
  // настроек (режим, границы) дозаполняются один раз, когда шаблоны появились.
  const modulesNormalized = useRef(false);
  useEffect(() => {
    if (!library.ready || modulesNormalized.current) return;
    modulesNormalized.current = true;
    setPreset((current) => {
      const modules = normalizeModules(current.modules);
      return JSON.stringify(modules) === JSON.stringify(current.modules) ? current : { ...current, modules };
    });
  }, [library.ready]);
  /**
   * Файлы объектов — вне пресета (`src/engine/assets.ts`).
   *
   * На старте подключается папка последнего сохранённого пресета
   * (`<имя>.assets` рядом с файлом), затем data URL из автосохранения
   * переезжают в хранилище webview, а файлы, на которые больше никто не
   * ссылается, удаляются: история отмены в этот момент пуста, вернуть ссылку
   * на них уже нечем. Так автосохранение остаётся маленьким, а хранилище не
   * растёт вечно.
   */
  useEffect(() => {
    let active = true;
    void (async () => {
      await attachPresetDisk(presetPath);
      if (!active) return;
      const extracted = await externalizePreset(presetRef.current);
      if (!active) return;
      if (extracted.changed) setPreset(extracted.preset);
      ensureAssetsOfPreset(extracted.preset);
      const lost = await ensureAssetsOfPresetSettled(extracted.preset);
      if (lost.length && active) {
        notify(`Не нашлись файлы: ${lost.join(", ")}. Импортируйте их заново`);
      }
      await pruneAssets(assetIdsOfPreset(extracted.preset));
    })();
    return () => { active = false; };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  /** Путь пресета запоминается: по нему на старте находится папка файлов. */
  useEffect(() => {
    try {
      if (presetPath) localStorage.setItem(PRESET_PATH_KEY, presetPath);
      else localStorage.removeItem(PRESET_PATH_KEY);
    } catch {
      // Приватный режим: путь просто не запомнится.
    }
  }, [presetPath]);

  const inputsRef = useRef(moduleInputs.inputs);
  const history = useRef(new History());
  /** Предпросмотр состояний: только для отрисовки, в пресет не попадает. */
  const [statePreview, setStatePreview] = useState<StatePreview | null>(null);
  const statePreviews=useRef(new PreviewOwnership<StatePreview>());
  const [statePreviewSource,setStatePreviewSource]=useState<string|null>(null);
  /**
   * Идёт перетаскивание на сцене.
   *
   * Вкладке «Состояния» это нужно, чтобы записать позу один раз — в конце жеста:
   * дельта жеста считается от его начала, и запись на каждом кадре копила бы её.
   */
  const [dragging, setDragging] = useState(false);
  const selectionRef = useRef(selection);
  const fileInput = useRef<HTMLInputElement>(null);
  const [filesOpen, setFilesOpen] = useState(false);
  const presetInput = useRef<HTMLInputElement>(null);
  presetRef.current = preset;
  inputsRef.current = moduleInputs.inputs;
  selectionRef.current = selection;

  const recordOverlayWindowSize = useCallback((width: number, height: number) => {
    setPreset((current) => {
      const config = current.overlay || normalizeOverlay(undefined);
      if (config.followCanvas === false && config.width === width && config.height === height) return current;
      return { ...current, overlay: { ...config, followCanvas: false, width, height } };
    });
  }, []);
  const overlay = useOverlayHost(preset, recordOverlayWindowSize);
  // Текстовый канал: последнее сообщение каждого модуля. Кадр получает уже
  // готовый текст, поэтому оверлею не нужен доступ к модулям.
  const textsRef = useRef<Record<string, { text: string; author?: string }>>({});
  const engineTexts = useMemo(() => textChannel(moduleInputs.externalTexts), [moduleInputs.externalTexts]);
  textsRef.current = engineTexts;
  /**
   * Цвета объектов из модулей: ядро их не считает, поэтому они собираются здесь
   * и уходят в отрисовку — в редакторе и в оверлей. Пока привязок нет, словарь
   * пустой и сцена рисуется своими цветами.
   */
  const resolveColors=useMemo(()=>createColorResolver(),[]);
  const engineColors = useMemo(
    () => resolveColors(preset, moduleInputs.inputs.values),
    [preset, moduleInputs.inputs],
  );
  // Оверлей живёт отдельной страницей и цветов не считает — ему их отдают
  // вместе с кадром. Иначе в редакторе цвет живой, а в OBS застывший.
  const setOverlayColors = overlay.setColors;
  useEffect(() => {
    setOverlayColors(engineColors);
  }, [engineColors, setOverlayColors]);
  const engine = useRigEngine(
    preset, inputsRef, paused || stopped, overlay.sinkRef, textsRef, moduleInputs.marks,
  );
  useEditorMedia(presetRef,engine.frameRef);
  useEditorSceneSample(presetRef,engine.frameRef,engineColors,engineTexts);
  moduleSourceFrame.current=()=>engine.frameRef.current;
  // Требование сцены к ядру считается **по содержимому**: правка формулы, не
  // использующей новых возможностей, требования не поднимает. Число из файла
  // сюда не подмешивается: оно говорит о том, чем файл записан, а не о том,
  // что в сцене есть сейчас — иначе удалённая фигура продолжала бы требовать
  // ядро 20 до следующего сохранения. Про файл, если он новее, сказано
  // отдельной строкой в подсказке.
  const needsReportData = useMemo(() => needsReport(preset), [preset]);
  const sceneNeeds = needsReportData.needs;
  const fileNeeds = Math.max(0, preset.needs ?? 0);
  const coreVerdictData = useMemo(
    () => coreVerdict(
      { core: engine.core ?? null, acceptsFrom: engine.acceptsFrom },
      { ...needsReportData, needs: sceneNeeds },
    ),
    [engine.core, engine.acceptsFrom, needsReportData, sceneNeeds],
  );
  const coreNote = engine.core === undefined ? null : coreVerdictData.detail;
  const coreBadge = engine.core === undefined ? false : Boolean(coreVerdictData.note);
  // О расхождении ядра говорим один раз вслух: подсказку в статусе легко не
  // заметить, а последствие (нули вместо формул) — уже потом.
  const coreWarned = useRef(false);
  useEffect(() => {
    if (!coreNote || coreWarned.current) return;
    coreWarned.current = true;
    notify(coreNote);
  }, [coreNote, notify]);
  // Паспорт собранной папки: в разработке файла нет, в сборке он рядом с
  // index.html. Нужен, чтобы поймать смешанную папку (старое ядро + новый код).
  const buildWarned = useRef(false);
  useEffect(() => {
    void loadBuildInfo().then((info) => {
      setBuildInfo(info);
      const message = buildInfoMessage(info);
      if (!message || buildWarned.current) return;
      buildWarned.current = true;
      notify(message, 9000);
    });
  }, [notify]);
  /**
   * Проверка обновлений.
   *
   * Сравнивается паспорт собранной папки с паспортом опубликованной сборки;
   * если она новее — считается, что именно сломается у открытой сцены, и
   * только потом предлагается обновление. `manual` — нажали кнопку, поэтому
   * о результате сообщаем и при «обновлений нет».
   */
  const buildInfoRef = useRef(buildInfo);
  buildInfoRef.current = buildInfo;
  const acceptsFromRef = useRef(engine.acceptsFrom);
  acceptsFromRef.current = engine.acceptsFrom;
  const checkUpdates = useCallback(async (manual: boolean) => {
    if (typeof navigator !== "undefined" && navigator.onLine === false) {
      if (manual) notify("Нет сети: проверить обновления не получилось", 6000);
      return;
    }
    const source = await fetchUpdateManifest();
    if (!source) {
      if (manual) notify("Репозиторий не ответил: проверить обновления не удалось", 6000);
      return;
    }
    const { manifest, url } = source;
    const local = buildInfoRef.current;
    const plan = planUpdate(local, manifest, versionString());
    if (plan.kind !== "newer" && plan.kind !== "refresh") {
      if (manual) {
        notify(plan.kind === "none"
          ? "Установлена последняя версия"
          : plan.kind === "older"
            ? `В репозитории сборка ${manifest.version} старше вашей (${local?.version ?? versionString()})`
            : plan.kind === "unknown"
              ? "Не удалось разобрать номер версии в репозитории"
              : "Слои версий разъехались: обновление не предлагаю, разбираться нужно руками",
        7000);
      }
      return;
    }
    if (!manual && skippedUpdate() === skipKey(manifest)) return;
    const channel = await updateChannel();
    if (!await installableUpdate(channel, local, manifest, manifestBaseUrl(url))) {
      if (manual) notify("Нет доступных обновлений для установки", 6000);
      return;
    }
    setUpdateOffer({
      manifest,
      base: manifestBaseUrl(url),
      kind: plan.kind,
      diff: plan.diff,
      issues: updateIssues(manifest, presetRef.current, acceptsFromRef.current ?? 1),
      channel,
    });
  }, [notify]);

  // Проверка на старте — не сразу: пусть сначала поднимется сцена и ядро.
  useEffect(() => {
    const timer = window.setTimeout(() => void checkUpdates(false), 4000);
    return () => window.clearTimeout(timer);
  }, [checkUpdates]);

  /** Установка: чем умеет — тем и ставим, иначе честная инструкция. */
  const installUpdate = useCallback(async (): Promise<string | null> => {
    if (!updateOffer) return null;
    if (updateOffer.channel === "agent") {
      await applyUpdateWithAgent(updateOffer.base + "build.json");
      window.setTimeout(() => window.location.reload(), 600);
      return null;
    }
    if (updateOffer.channel === "app") {
      await applyUpdateApp(updateOffer.manifest, updateOffer.base);
      return null;
    }
    return `Закройте это окно и снова запустите app-start.bat: лаунчер подтянет `
      + `${updateOffer.manifest.version} и пересоберёт проект. Пресеты и файлы останутся на месте.`;
  }, [updateOffer]);

  const overlayConfig = preset.overlay || normalizeOverlay(undefined);
  const primaryId = selection.at(-1) ?? null;
  // Предпросмотр принадлежит тому объекту, который был открыт во вкладке.
  useLayoutEffect(() => { statePreviews.current.clear();setStatePreview(null);setStatePreviewSource(null); }, [primaryId]);
  useLayoutEffect(()=>{
    if(!statePreviewSource)return;
    const panel=workspace.panels.find(p=>p.id===statePreviewSource);
    const root=panel?.window==='open'?workspace.detached[panel.host??panel.id]:panel?.window?null:workspace.root;
    if(!panel||!dockLeaves(root??null).some(leaf=>leaf.active===panel.id)){
      statePreviews.current.update(statePreviewSource,null);setStatePreview(null);setStatePreviewSource(null);
    }
  },[workspace,statePreviewSource]);
  const selected = preset.objects.find((object) => object.id === primaryId) || null;
  // Порядок важен: последний элемент — основной объект, его и показывает инспектор.
  const selectedObjects = selection
    .map((id) => preset.objects.find((object) => object.id === id))
    .filter((object): object is RigObject => !!object);
  const historyState = useMemo(() => ({
    canUndo: history.current.canUndo,
    canRedo: history.current.canRedo,
    undoLabel: history.current.undoLabel,
    redoLabel: history.current.redoLabel,
  }), [historyVersion]);
  const globalNames = preset.globals.split("\n").map((line) => line.match(/^\s*([A-Za-z0-9_]+)\s*=/)?.[1]).filter((name): name is string => !!name);

  const snapshot = useCallback((): HistorySnapshot => ({
    preset: presetRef.current,
    selection: selectionRef.current,
    projectId: historyProjectId.current,
  }), []);

  const bumpHistory = useCallback(() => setHistoryVersion((value) => value + 1), []);

  /** Запомнить состояние перед изменением. */
  const pushUndo = useCallback((label = "Изменение", coalesce?: string) => {
    history.current.record(snapshot(), label, coalesce);
    bumpHistory();
  }, [snapshot, bumpHistory]);

  const commit = useCallback((
    next: RigPreset | ((current: RigPreset) => RigPreset),
    options: boolean | CommitOptions = true,
  ) => {
    const settings: CommitOptions = typeof options === "boolean" ? { record: options } : options;
    if (settings.record !== false) pushUndo(settings.label || "Изменение", settings.coalesce);
    setPreset(next);
  }, [pushUndo]);

  const applySnapshot = useCallback((value: HistorySnapshot) => {
    const restored=assistantSafeHistoryPreset(value,presetRef.current,historyProjectId.current);
    if(value.projectId&&value.projectId!==historyProjectId.current){historyProjectId.current=value.projectId;setProjectGeneration(v=>v+1);}
    setPreset(restored);
    setSelection(value.selection.filter((id) => value.preset.objects.some((object) => object.id === id)));
    setRenameId(null);
    bumpHistory();
  }, [bumpHistory]);

  const undo = useCallback(() => {
    const previous = history.current.undo(snapshot());
    if (previous) applySnapshot(previous);
  }, [applySnapshot, snapshot]);

  const redo = useCallback(() => {
    const next = history.current.redo(snapshot());
    if (next) applySnapshot(next);
  }, [applySnapshot, snapshot]);

  const selectOnly = useCallback((id: string | null) => setSelection(id ? [id] : []), []);
  const toggleSelection = useCallback((id: string) => setSelection((current) => toggleId(current, id)), []);
  const selectRange = useCallback((ids: string[]) => setSelection(ids), []);
  const selectMany = useCallback((ids: string[], mode: "replace" | "add") => {
    setSelection((current) => (mode === "add"
      ? [...current.filter((id) => !ids.includes(id)), ...ids]
      : ids));
  }, []);

  /** Возвращает `true`, если файл действительно записан: это нужно обновлению. */
  const filePathRef=useRef(presetPath);filePathRef.current=presetPath;
  const saveFile=useCallback((as=false,automatic=false):Promise<boolean>=>{
   if(automatic&&fileWrite.current.busy)return Promise.resolve(false);
   return fileWrite.current.run(async()=>{
    try {
      // Never open Save As on a timer, or download repeated browser copies.
      if(automatic&&(!isTauri()||!filePathRef.current))return false;
      notify('Сохранение…',60_000);
      const {snapshot,result}=await saveEditorSnapshot(
        ()=>dockApi.current?.flush()??Promise.resolve(),
        ()=>presetRef.current,
        snapshot=>as?savePresetAs(snapshot):savePreset(snapshot,filePathRef.current),
      );
      savedPresetRef.current=snapshot;
      if(!result.downloaded){filePathRef.current=result.path;setPresetPath(result.path);setSavedAt(new Date().toLocaleTimeString("ru-RU",{hour:"2-digit",minute:"2-digit"}));}
      notify(withMissing(result.downloaded?"Браузерный режим: файл скачан":`Сохранено · ${fileNameOf(result.path)||"пресет"} · ${new Date().toLocaleTimeString("ru-RU")}`,result.missing),5000);
      return true;
    }catch(reason){notify('Сохранение не выполнено',5000);reportFileError(reason);return false;}
   },as?'save-as':'save');
  },[notify]);
  const saveCurrent=useCallback(()=>saveFile(),[saveFile]);
  const closeDependencies=useRef<import('./engine/editorFileFlow').EditorCloseDependencies>(null!);
  closeDependencies.current={
    flush:async()=>{await fileWrite.current.idle();await dockApi.current?.flush();},
    dirty:()=>savedPresetRef.current!==presetRef.current,
    warn:()=>preferences.warnUnsaved,
    save:saveCurrent,
    persistRecovery:()=>localStorage.setItem(PRESET_KEY,JSON.stringify(stripTrackerProfile(presetRef.current))),
    closeOutputs:async()=>{await Promise.all([closeOverlayWindow(),closeCaptureWindow()]);},
    prompt:setClosePrompt,error:reportFileError,
  };
  const closeFlow=useRef<EditorCloseFlow|null>(null);
  if(!closeFlow.current)closeFlow.current=new EditorCloseFlow(()=>closeDependencies.current);
  closeRequest.current=finish=>closeFlow.current!.request(finish);
  useEffect(()=>{
    const beforeUnload=(event:BeforeUnloadEvent)=>{
      if(preferences.warnUnsaved&&savedPresetRef.current!==presetRef.current&&!isTauri()){event.preventDefault();event.returnValue='';}
    };
    window.addEventListener('beforeunload',beforeUnload);
    return ()=>window.removeEventListener('beforeunload',beforeUnload);
  },[preferences.warnUnsaved]);
  useEffect(()=>{
    if(!preferences.autosave||!isTauri()||!presetPath)return;
    const timer=window.setInterval(()=>{void saveFile(false,true);},preferences.autosaveMinutes*60_000);
    return ()=>window.clearInterval(timer);
  },[preferences.autosave,preferences.autosaveMinutes,presetPath,saveFile]);

  /**
   * Файлы, на которые ссылается сцена: по этому набору панель файлов понимает,
   * что можно убрать. Набор мемоизируется — иначе новый `Set` на каждый кадр
   * заставлял бы панель перечитывать хранилище.
   */
  const usedAssetIds = useMemo(() => assetIdsOfPreset(preset), [preset]);
  /** Сцена плюс снимки истории: файлы из-под Ctrl+Z уборка не трогает. */
  const keepAssetIds = useMemo(
    () => new Set([...usedAssetIds, ...history.current.assetIds()]),
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [usedAssetIds, historyState],
  );
  useEffect(() => retainAssetUrls(usedAssetIds), [usedAssetIds]);

  /** «Сохранить как…» всегда спрашивает папку и имя; в браузере такого диалога нет. */
  const saveCurrentAs = useCallback(async () => {
    if (!isTauri()) {
      notify("Выбор папки доступен в приложении. В браузере файл сохраняется кнопкой «Сохранить»");
      return;
    }
    await saveFile(true);
  }, [notify,saveFile]);

  /**
   * Открывает пресет. Если набор модулей отличается от текущего, сначала
   * спрашиваем: применить модули пресета, оставить текущие или отключить все.
   */
  const applyOpenedPreset = useCallback((next: RigPreset, path: string | null) => {
    // Чужой риг не приносит с собой адрес телефона: машинные настройки трекера
    // в профиль не переезжают, а из открытого пресета просто уходят.
    const opened = stripTrackerProfile(next);
    const incoming = opened.modules;
    if (!sameModules(presetRef.current.modules, incoming)) {
      setPending({ preset: opened, path });
      return;
    }
    setProjectGeneration(v=>v+1);
    commit(opened, { label: "Открытие пресета" });
    historyProjectId.current=crypto.randomUUID();
    savedPresetRef.current = opened;
    setPresetPath(path);
    setSavedAt(null);
    setSelection(opened.objects[0] ? [opened.objects[0].id] : []);
  }, [commit]);

  const resolvePending = useCallback((choice: "apply" | "keep" | "disable") => {
    if (!pending) return;
    const modules = choice === "apply"
      ? pending.preset.modules
      : choice === "keep"
        ? presetRef.current.modules
        : [];
    const result: RigPreset = { ...pending.preset, modules };
    savedPresetRef.current = result;
    setPending(null);
    setProjectGeneration(v=>v+1);
    commit(result, {
      label: choice === "apply" ? "Модули пресета" : choice === "disable" ? "Модули отключены" : "Пресет с текущими модулями",
    });
    historyProjectId.current=crypto.randomUUID();
    setPresetPath(pending.path);
    setSavedAt(null);
    setSelection(result.objects[0] ? [result.objects[0].id] : []);
    notify(choice === "apply"
      ? "Применены модули пресета"
      : choice === "disable"
        ? "Входы отключены: все значения нулевые"
        : "Оставлен текущий набор модулей");
  }, [pending, commit, notify]);

  /**
   * Отказ открыть пресет: несовместимую версию показываем диалогом со списком
   * того, что может не работать, — тост для этого слишком короткий и исчезает.
   */
  const explainOpenError = useCallback((reason: unknown, fileName: string | null): boolean => {
    if (reason instanceof IncompatiblePresetError) {
      setIncompatible({ report: reason.report, fileName, opened: false });
      return true;
    }
    return false;
  }, []);

  const openFile = useCallback(async () => {
    if (!isTauri()) { presetInput.current?.click(); return; }
    try {
      const result = await openPresetFile();
      applyOpenedPreset(result.preset, result.path);
      notify(withMissing(`Открыт ${fileNameOf(result.path) || "пресет"}`, result.missing));
      // Открылось, но записано другой сборкой: показываем, что может не работать.
      if (result.report?.issues.length) {
        setIncompatible({ report: result.report, fileName: fileNameOf(result.path), opened: true });
      }
    } catch (reason) {
      if (explainOpenError(reason, null)) return;
      const message = reason instanceof Error ? reason.message : String(reason);
      if (!/отмен/i.test(message)) notify(message);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [applyOpenedPreset, notify, explainOpenError]);

  const togglePause = useCallback(() => {
    setStopped(false);
    setPaused((value) => !value);
  }, []);

  /** Стоп: пауза + нейтральная поза + сброс состояния движка (smooth, spring, autoblink). */
  const stopTimeline = useCallback(() => {
    setStopped(true);
    setPaused(true);
    // Счётчики `hits` живут в состоянии ввода, а не в движке: их тоже обнуляем,
    // иначе после стопа счёт продолжается с прежнего числа.
    moduleInputs.resetPointerHits();
  }, [moduleInputs]);

  const newPreset = useCallback(() => {
    setProjectGeneration(v=>v+1);
    const empty = createEmptyPreset();
    commit(empty, { label: "Новый пресет" });
    historyProjectId.current=crypto.randomUUID();
    setPresetPath(null);
    setSavedAt(null);
    setSelection([]);
    notify("Создан пустой пресет");
  }, [commit, notify]);

  useEffect(() => {
    const timer = window.setTimeout(() => {
      try { localStorage.setItem(PRESET_KEY, JSON.stringify(stripTrackerProfile(preset))); }
      catch { notify("Не удалось автосохранить: превышена квота браузера"); }
    }, 700);
    return () => window.clearTimeout(timer);
  }, [preset, notify]);

  /**
   * Окно оверлея и окно захвата по умолчанию равны холсту, поэтому при смене
   * размера холста они должны переехать вместе с ним — иначе риг окажется
   * вписан в окно другого размера и «поедет» по масштабу.
   */
  useEffect(() => {
    void applyOverlayWindow(preset.overlay || normalizeOverlay(undefined), preset.canvas);
    void applyCaptureWindow(preset.overlay || normalizeOverlay(undefined), preset.canvas);
  }, [preset.canvas.width, preset.canvas.height, preset.overlay?.followCanvas,
    preset.overlay?.width, preset.overlay?.height]);

  useEffect(() => {
    if (stopped) engine.resetTimeline();
    overlay.setFrozen(stopped, presetRef.current,engine.frameRef.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [stopped]);

  useEffect(() => {
    const timer = window.setTimeout(() => localStorage.setItem(GUIDES_KEY, JSON.stringify(layout)), 250);
    return () => window.clearTimeout(timer);
  }, [layout]);

  /** F2: переименование на месте в дереве, а если оно свёрнуто — в инспекторе. */
  const requestRename = useCallback((id: string | null) => {
    if (!id) return;
    if (!document.querySelector(".tree-row")?.getClientRects().length) {
      const input = document.querySelector<HTMLInputElement>(".inspector-title input");
      if (input) { input.focus(); input.select(); return; }
    }
    setRenameId(id);
  }, []);

  const renameObject = useCallback((id: string, name: string) => {
    const current = presetRef.current;
    const object = current.objects.find((item) => item.id === id);
    setRenameId(null);
    const trimmed = name.trim();
    if (!object || !trimmed || trimmed === object.name) return;
    commit({
      ...current,
      objects: current.objects.map((item) => (item.id === id ? { ...item, name: trimmed } : item)),
    }, { label: `Переименование «${object.name}»` });
  }, [commit]);

  /** Перестановка объектов в структуре: она же меняет порядок отрисовки при равном слое. */
  const reorderSelected = useCallback((ids: string[], targetId: string, position: "before" | "after") => {
    const current = presetRef.current;
    const objects = reorderObjects(current.objects, ids, targetId, position);
    if (objects === current.objects) return;
    commit({ ...current, objects }, { label: "Перестановка объектов" });
  }, [commit]);

  /** Сдвиг выделения на строку вверх/вниз (Alt+↑ / Alt+↓). */
  const moveSelected = useCallback((direction: -1 | 1) => {
    const current = presetRef.current;
    const neighbor = reorderNeighbor(current.objects, selectionRef.current, direction);
    if (neighbor) reorderSelected(selectionRef.current, neighbor.targetId, neighbor.position);
  }, [reorderSelected]);

  /**
   * Горячие клавиши. Сравниваем `event.code`, а не `event.key`: при русской
   * раскладке Ctrl+Z приходит как «я», и на `key` сочетания просто не срабатывают.
   */
  const deleteRef = useRef<() => void>(() => {});
  useEffect(() => {
    const keyboard = (event: KeyboardEvent) => {
      const target = event.target as HTMLElement;
      const editing = target.tagName === "INPUT" || target.tagName === "TEXTAREA" || !!target.closest(".cm-editor,[contenteditable=true],select");
      if(target.closest('[role=dialog],[role=alertdialog]'))return;
      const command = event.ctrlKey || event.metaKey;
      if (commandMatches("save",event)||commandMatches("saveAs",event)) {
        event.preventDefault();
        if (commandMatches("saveAs",event)) void saveCurrentAs(); else void saveCurrent();
        return;
      }
      if (editing) return;
      if(event.key==="Escape"&&(toolRef.current==="deform"||toolRef.current==="warp")){
        event.preventDefault();setTool("move");return;
      }
      if (commandMatches("undo",event)) {
        event.preventDefault();undo();
      } else if (commandMatches("redo",event)) {
        event.preventDefault(); redo();
      } else if (commandMatches("rename",event)) {
        event.preventDefault();
        requestRename(selectionRef.current.at(-1) ?? null);
      } else if (commandMatches("up",event)) {
        event.preventDefault();
        moveSelected(-1);
      } else if (commandMatches("down",event)) {
        event.preventDefault();
        moveSelected(1);
      } else if (event.code === "Delete" || event.code === "Backspace") {
        // Delete и Backspace удаляют выделение; в полях ввода до этого места не доходит.
        event.preventDefault();
        deleteRef.current();
      } else if (commandMatches("stop",event)) {event.preventDefault();stopTimeline();}
      else if (commandMatches("pause",event)) {event.preventDefault();togglePause();}
      else if (!command && !event.altKey && toolForCode(event.code)) chooseTool(toolForCode(event.code)!);
    };
    window.addEventListener("keydown", keyboard);
    return () => window.removeEventListener("keydown", keyboard);
  }, [redo, undo, saveCurrent, saveCurrentAs, stopTimeline, togglePause, requestRename, moveSelected, chooseTool]);


  const updateObject = useCallback((next: RigObject, options: boolean | CommitOptions = true) => {
    // Маска живёт в скрипте объекта (управляемый блок), поэтому правка
    // настроек в инспекторе обязана переписать блок. Сравниваем по JSON:
    // точки — массив, по ссылке он меняется на каждой правке.
    const withMask = (() => {
      const before = JSON.stringify(next.mask ?? null);
      const after = JSON.stringify(parseMaskBlock(next.script) ?? null);
      return before === after ? next : { ...next, script: writeMaskBlock(next.script, next.mask) };
    })();
    commit((current) => {
      const previous = current.objects.find((object) => object.id === withMask.id);
      const edited=previous?clearChangedBaseBindings(previous,withMask):withMask;
      const objects = current.objects.map((object) => object.id === withMask.id ? edited : object);
      // Поворот, масштаб и сдвиг родителя тянут за собой потомков — иначе
      // группа «отклеивается» от своих детей.
      const propagated = previous
        ? propagateBase(objects, withMask.id, previous.base, withMask.base)
        : objects;
      return { ...current, objects: propagated };
    }, options);
  }, [commit]);

  /**
   * Настройки текста из вкладки «Поведение»: шрифт, оформление и источник строки.
   * Один шаг истории на всю пачку — Ctrl+Z возвращает все объекты сразу.
   */
  const updateTextObjects = useCallback((next: RigObject[]) => {
    if (!next.length) return;
    commit((current) => {
      const byId = new Map(next.map((object) => [object.id, object]));
      return {
        ...current,
        objects: current.objects.map((object) => byId.get(object.id) ?? object),
      };
    }, { label: next.length > 1 ? `Текст · ${next.length} объектов` : "Текст", coalesce: "text-settings" });
  }, [commit]);

  /**
   * Привязка цветов из модулей сразу у нескольких объектов: один шаг истории,
   * чтобы Ctrl+Z возвращал всю пачку.
   */
  const updateColorObjects = useCallback((next: RigObject[]) => {
    if (!next.length) return;
    commit((current) => {
      const byId = new Map(next.map((object) => [object.id, object]));
      return {
        ...current,
        objects: current.objects.map((object) => byId.get(object.id) ?? object),
      };
    }, { label: next.length > 1 ? `Цвет · ${next.length} объектов` : "Цвет", coalesce: "object-color" });
  }, [commit]);

  /**
   * Правка пресета поведения сразу у нескольких объектов: один шаг истории на
   * всех, чтобы Ctrl+Z возвращал всю пачку, а не по одному объекту.
   */
  const updateScripts = useCallback((scripts: Record<string, string>, label = "Поведение", record = true) => {
    const ids = Object.keys(scripts);
    if (!ids.length) return;
    commit((current) => ({
      ...current,
      objects: current.objects.map((object) => (
        scripts[object.id] === undefined || scripts[object.id] === object.script
          ? object
          : { ...object, script: scripts[object.id] }
      )),
    }), { label: ids.length > 1 ? `${label} · ${ids.length} объектов` : label, coalesce: "behaviour", record });
  }, [commit]);

  /** Состояния объекта — тот же путь, что у поведения: один шаг истории. */
  const updateStateScripts = useCallback((scripts: Record<string, string>) => {
    updateScripts(scripts, "Состояния");
  }, [updateScripts]);

  /**
   * Служебные строки блока состояний (зеркала живого вклада) — молча.
   *
   * Это сгенерированный текст, а не правка автора: отменять его в истории
   * нечего, а лишний шаг «Состояния» на каждое открытие вкладки мешал бы.
   */
  const normalizeStateScripts = useCallback((scripts: Record<string, string>) => {
    updateScripts(scripts, "Состояния", false);
  }, [updateScripts]);

  /** Абсолютные значения базовой позы для всей выборки (инспектор при мультивыделении). */
  /**
   * Пивот — это база объекта, поэтому здесь не `updateObject`: он тянет детей
   * через `propagateBase`, а при перестановке пивота картинка и дети обязаны
   * остаться на месте. `repivot` сам решает, кого сдвинуть.
   */
  const pivotObject = useCallback((id: string, base: { x: number; y: number }, pivot: { x: number; y: number }) => {
    const frame = engine.snapshot;
    commit((current) => ({
      ...current,
      objects: repivot(current.objects, id, base, pivot, (objectId) => frame?.objects[objectId] ?? null),
    }), { label: "Пивот" });
  }, [commit, engine.snapshot]);

  /**
   * Деформация из сцены. Отдельную запись истории не создаёт: снимок для
   * отмены кладёт начало перетаскивания (`onDragStart`), и весь жест целиком
   * откатывается одним Ctrl+Z.
   */
  const artPasteObject=useCallback((id:string,clip:ArtMeshClip,scale:ArtMeshPasteScale,pose:boolean)=>{
    commit(current=>({...current,objects:current.objects.map(o=>o.id===id?pasteArtMesh(o,clip,scale,pose):o)}),{label:"Вставка артмеша"});
  },[commit]);

  const artBatchObjects=useCallback((meshes:ArtMeshReplacement[],inherit:boolean)=>{
    if(!meshes.length)return;
    commit(current=>replaceArtMeshes(current,meshes,inherit),{label:"Подготовка потомков к деформации"});
  },[commit]);

  const artTopologyObject=useCallback((id:string,command:ArtTopologyCommand)=>{
    commit(current=>({...current,objects:current.objects.map(o=>o.id===id?editArtTopology(o,command):o)}),{label:command.type==="paste"?"Вставка фрагмента артмеша":command.type==="autoEdges"?"Создание автолиний артмеша":command.type==="addEdges"?"Ручные рёбра артмеша":command.type==="triangulate"?"Соединение точек артмеша":command.type==="start"?"Создание ручного артмеша":command.type==="create"?"Создание вершины артмеша":command.type==="insert"?"Вставка вершины артмеша":command.type==="remove"?"Удаление вершин артмеша":command.type==="addFace"?"Создание грани артмеша":"Удаление грани артмеша"});
  },[commit]);

  const artMeshObject=useCallback((id:string,artMesh:ArtDeformation,artPose:ArtOffsets,regenerate=false,dimensions?:{width:number;height:number})=>{
    const update=(current:RigPreset)=>({...current,objects:current.objects.map(object=>{
      if(object.id!==id)return object;
      const next={...object,artMesh,artPose};
      if(regenerate)return replaceArtObjectMesh(object,artMesh,dimensions);
      return next;
    })});
    if(regenerate)commit(update,{label:"Генерация артмеша"});else setPreset(update);
  },[commit,setPreset]);

  /**
   * Базовая поза выделения. `record: false` — предпросмотр состояния: он двигает
   * объект на сцене, но шагом истории не становится, иначе перетаскивание
   * ползунка таймлайна забивало бы отмену.
   */
  const baseGesture=useRef<{objects:RigObject[];frame:RigFrame|null}|null>(null);
  const updateSelectedBases = useCallback((patch: Partial<BasePose>, coalesce = "multi-base", record = true) => {
    const current = presetRef.current;
    // Потомки едут за базой выделенного: у группы иначе двигался бы один пивот.
    const objects = withBases(current.objects, selectionRef.current, (base) => ({ ...base, ...patch })).map(object=>selectionRef.current.includes(object.id)?clearEditedBaseBindings(object,patch):object);
    commit({ ...current, objects }, { label: "Правка выделения", coalesce, record });
  }, [commit]);

  const updateSelectedBaseValue=useCallback((field:BaseBindableField,value:number|string)=>{
    if(typeof value==='number'){
      if(field==='layer'){
        commit(current=>({...current,objects:current.objects.map(object=>selectionRef.current.includes(object.id)?{...setBaseBinding(object,field,value),script:setScriptValue(object.script,'layer',String(value))}:object)}),{label:"Слой выделения"});
      }else updateSelectedBases({[field]:value});
      return;
    }
    commit(current=>({...current,objects:current.objects.map(object=>selectionRef.current.includes(object.id)?setBaseBinding(object,field,value):object)}),{label:"Переменная базовой позы"});
  },[commit,updateSelectedBases]);

  /**
   * Предпросмотр состояния — только отрисовка.
   *
   * База объекта не меняется: сцена рисует копию пресета с подменённой базой.
   * Поэтому уход из вкладки сам возвращает объект на место, а отменять нечего —
   * истории у предпросмотра нет.
   */
  const previewState = useCallback((preview: StatePreview | null, objectId?: string, source="default") => {
    // Объект вкладки приходит явно: последний в выделении — не всегда он.
    const id = objectId || selectionRef.current.at(-1);
    setStatePreview(statePreviews.current.update(source,id&&preview?{...preview,id}:null));
    setStatePreviewSource(statePreviews.current.owner);
  }, []);

  /**
   * Вернуть авторскую базу после записи позы.
   *
   * Запись берёт дельту из движения руками; база возвращается на место, иначе
   * поза наложилась бы поверх уже сдвинутой базы. Шага истории нет: жест уже
   * записан началом перетаскивания.
   */
  const restoreBase = useCallback((base: Partial<BasePose>, objectId?: string) => {
    const id = objectId || selectionRef.current.at(-1);
    if (!id) return;
    const current = presetRef.current;
    const objects = withBases(current.objects, [id], (before) => ({ ...before, ...base }));
    commit({ ...current, objects }, { label: "Запись позы", coalesce: "state-record", record: false });
  }, [commit]);

  /** Относительный сдвиг всей выборки. */
  const offsetSelected = useCallback((delta: { x?: number; y?: number }) => {
    const current = presetRef.current;
    const shift = (base: BasePose): BasePose => ({ ...base, x: base.x + (delta.x || 0), y: base.y + (delta.y || 0) });
    // Сдвиг выделения тянет и потомков — как перетаскивание на сцене.
    const objects = clearChangedBases(current.objects,withBases(current.objects, selectionRef.current, shift),selectionRef.current);
    commit({ ...current, objects }, { label: "Смещение выделения", coalesce: "multi-offset" });
  }, [commit]);

  /** Окружение сцены: общее для всех материалов, поэтому хранится в пресете. */
  const setEnvironment = useCallback((environment: EnvironmentSpec) => {
    commit((current) => ({ ...current, environment }), { label: "Окружение сцены", coalesce: "environment" });
  }, [commit]);

  const setSelectedLayer = useCallback((layer: number) => {
    const current = presetRef.current;
    const ids = new Set(selectionRef.current);
    commit({
      ...current,
      objects: current.objects.map((object) => (ids.has(object.id)
        ? { ...clearEditedBaseBindings(object,{layer}), base: { ...object.base, layer }, script: setScriptValue(object.script, "layer", String(layer)) }
        : object)),
    }, { label: "Слой выделения", coalesce: "multi-layer" });
  }, [commit]);

  /** «Показать/скрыть все» в мультивыделении — тоже только флаг enabled. */
  const setSelectedVisible = useCallback((visible: number) => {
    const current = presetRef.current;
    const ids = new Set(selectionRef.current);
    commit({
      ...current,
      objects: current.objects.map((object) => (ids.has(object.id)
        ? { ...object, enabled: visible !== 0 }
        : object)),
    }, { label: visible ? "Показать выделение" : "Скрыть выделение" });
  }, [commit]);

  /** Модули живут в пресете, поэтому их правки попадают в историю. */
  const updateModules = useCallback((modules: ModuleInstance[], label?: string) => {
    const current = presetRef.current;
    commit(synchronizePhysicsNames(current,modules), { label: label || "Модули" });
  }, [commit]);

  /**
   * Импорт файлов: один вход для картинок, анимаций, видео и звука.
   *
   * Тип объекта определяется по самому файлу (`inspectFile`): обычная картинка
   * становится спрайтом, анимация, видео и звук — медиа-объектом с нужными
   * настройками воспроизведения. Отдельных кнопок «добавить видео» поэтому нет.
   */
  const importFiles = async (files: FileList | null) => {
    if (!files?.length) return;
    pushUndo("Импорт файлов");
    const current = presetRef.current;
    // Все объекты встают в центр холста: раньше каждый следующий сдвигался на
    // 28 px, и пачка картинок уезжала по диагонали.
    const centerX = Math.round(current.canvas.width / 2);
    const centerY = Math.round(current.canvas.height / 2);
    const added: RigObject[] = [];
    const failed: string[] = [];
    try {
      for (const file of Array.from(files)) {
        // Плохой файл не отменяет пачку: остальные импортируются, а про этот
        // пользователь получает строку с причиной.
        const inspected = await inspectFile(file).catch((reason: unknown) => {
          failed.push(reason instanceof Error ? reason.message : `${file.name}: не удалось прочитать файл`);
          return null;
        });
        if (!inspected) continue;
        const id = uniqueId([...current.objects, ...added], inspected.name);
        if (inspected.kind === "media") {
          added.push(makeMedia(
            id, inspected.name,
            {
              src: inspected.src,
              type: inspected.mediaType ?? "image",
              fileName: file.name,
              loop: true,
              // Звук по умолчанию стартует сразу: так его слышно без скрипта,
              // а `pause()`/`stop()` и параметр `play` его останавливают.
              autoplay: inspected.mediaType === "audio",
            },
            inspected.width, inspected.height, centerX, centerY,
          ));
        } else {
          added.push(makeSprite(id, inspected.name, inspected.src, inspected.width, inspected.height, centerX, centerY));
        }
      }
      setPreset({ ...current, objects: parentNewObject([...current.objects, ...added], added, selectionRef.current) });
      const last = added.at(-1);
      setSelection(last ? [last.id] : []);
      const media = added.filter((object) => object.kind === "media").length;
      const summary = media === added.length
        ? `Добавлено медиа: ${media}`
        : `Добавлено объектов: ${added.length} (медиа: ${media})`;
      notify(failed.length ? `${summary} · не принято: ${failed.join("; ")}` : summary);
    } catch (reason) {
      notify(reason instanceof Error ? reason.message : "Не удалось импортировать файл");
    }
  };

  /** Текстовый объект: шаблон с подстановками из текстового канала. */
  const addText = () => {
    const current = presetRef.current;
    const id = uniqueId(current.objects, "text");
    const spot = groupSpot(current, selectionRef.current);
    const object = makeText(id, "Новый текст", { template: "Текст" }, 640, 160, spot.x, spot.y);
    const objects = parentNewObject([...current.objects, object], [object], selectionRef.current);
    commit({ ...current, objects }, { label: "Новый текст" });
    setSelection([id]);
  };

  /**
   * Объект-фигура: контуры, которые можно двигать и анимировать, и которыми
   * маскируются другие объекты. Рамка — 320×220, чтобы перо сразу было где
   * развернуться.
   */
  const addShape = () => {
    const current = presetRef.current;
    const id = uniqueId(current.objects, "shape");
    const spot = groupSpot(current, selectionRef.current);
    const object = makeShape(id, "Новая фигура", 320, 220, spot.x, spot.y);
    const objects = parentNewObject([...current.objects, object], [object], selectionRef.current);
    commit({ ...current, objects }, { label: "Новая фигура" });
    setSelection([id]);
  };

  /**
   * Объект освещения: пятно поверх сцены.
   *
   * Ставится в центр холста, чтобы свет сразу было видно, и получает обычный
   * скрипт объекта — значит, ему доступны все настройки «Поведения»: видимость
   * по рту и морганию, покачивание, следование за мышью.
   */
  const addLight = () => {
    const current = presetRef.current;
    const id = uniqueId(current.objects, "light");
    const spot = groupSpot(current, selectionRef.current);
    const object = makeLight(id, "Свет", spot.x, spot.y, undefined, current.canvas);
    const objects = parentNewObject([...current.objects, object], [object], selectionRef.current);
    commit({ ...current, objects }, { label: "Новый свет" });
    setSelection([id]);
  };

  /**
   * Открытая тяга мышью (точка пера): состояние для отмены запоминается один
   * раз, на первом движении, а не на каждое событие мыши. Повторный
   * `beginLiveEdit` внутри той же тяги ничего не делает — иначе одно
   * перетаскивание давало бы десятки шагов истории.
   */
  const liveEdit = useRef<string | null>(null);
  const beginLiveEdit = useCallback((label: string) => {
    if (liveEdit.current) return;
    liveEdit.current = label;
    pushUndo(label);
  }, [pushUndo]);
  const endLiveEdit = useCallback(() => {
    if (!liveEdit.current) return;
    liveEdit.current = null;
    bumpHistory();
  }, [bumpHistory]);

  /**
   * Перо на сцене: точки контура правятся без отдельной истории на каждую.
   * `live` — движение внутри тяги: пишем историю один раз, дальше только
   * состояние пресета.
   */
  const penPoints = useCallback((
    objectId: string, itemId: string, points: Vec2[], smoothPoints: number[], live = false,
  ) => {
    const current = presetRef.current;
    const object = current.objects.find((item) => item.id === objectId);
    if (!object?.shape) return;
    const items = object.shape.items.map((item) => (
      item.id === itemId ? { ...item, points, smoothPoints } : item
    ));
    if (live) beginLiveEdit("Перетаскивание точки");
    updateObject(
      { ...object, shape: { ...object.shape, items } },
      live ? { record: false } : { label: "Контур фигуры", coalesce: "pen" },
    );
  }, [beginLiveEdit, updateObject]);

  /**
   * Сила сглаживания точки из пера (Alt+клик по точке).
   *
   * Тип соединения — свойство точки, а не контура: в одном контуре спокойно
   * живут острый угол и плавная дуга.
   */
  /** Перо: клик по первой точке замыкает контур. */
  const penClosed = useCallback((objectId: string, itemId: string, closed: boolean) => {
    const current = presetRef.current;
    const object = current.objects.find((item) => item.id === objectId);
    if (!object?.shape) return;
    const items = object.shape.items.map((item) => (item.id === itemId ? { ...item, closed } : item));
    updateObject(
      { ...object, shape: { ...object.shape, items } },
      { label: closed ? "Контур замкнут" : "Контур разомкнут" },
    );
  }, [updateObject]);

  const penSmoothing = useCallback((objectId: string, itemId: string, index: number, value: number) => {
    const current = presetRef.current;
    const object = current.objects.find((item) => item.id === objectId);
    const item = object?.shape?.items.find((entry) => entry.id === itemId);
    if (!object?.shape || !item) return;
    const smoothing = item.points.map((_, at) => (at === index ? value : (item.smoothPoints[at] ?? 0)));
    const items = object.shape.items.map((entry) => (
      entry.id === itemId ? { ...entry, smoothPoints: smoothing } : entry
    ));
    updateObject(
      { ...object, shape: { ...object.shape, items } },
      { label: value > 0 ? "Точка: кривая" : "Точка: угол" },
    );
  }, [updateObject]);

  /** Удаление всей выборки: дети удалённых переезжают к ближайшему живому предку. */
  const deleteSelected = () => {
    const current = presetRef.current;
    const ids = selectionRef.current.filter((id) => current.objects.some((object) => object.id === id));
    if (!ids.length) return;
    const doomed = new Set(ids);
    const byId = new Map(current.objects.map((object) => [object.id, object]));
    const replacementOf = new Map<string, string | null>();
    for (const id of ids) {
      let parent = byId.get(id)?.parentId ?? null;
      const seen = new Set<string>();
      while (parent && doomed.has(parent) && !seen.has(parent)) {
        seen.add(parent);
        parent = byId.get(parent)?.parentId ?? null;
      }
      replacementOf.set(id, parent);
    }
    const objects = current.objects.filter((object) => !doomed.has(object.id)).map((object) => {
      let updated = object.parentId && doomed.has(object.parentId)
        ? setParent(object, replacementOf.get(object.parentId) ?? null)
        : object;
      // Явные источники деформации не должны переживать удалённый объект.
      // Сохраняем [] (не undefined), чтобы не включить наследование всех предков.
      if (updated.deformSources?.some(id => doomed.has(id))) {
        updated = { ...updated, deformSources: updated.deformSources.filter(id => !doomed.has(id)) };
      }
      // Маска на удалённую фигуру — ссылка в пустоту: объект снова виден целиком.
      if (updated.mask?.kind === "shape" && doomed.has(updated.mask.shapeId)) {
        updated = { ...updated, mask: undefined };
      }
      let script = updated.script;
      for (const [removed, replacement] of replacementOf) {
        if (!replacement || !script.includes(removed)) continue;
        script = script.replace(new RegExp(`\\b${removed}\\b`, "g"), replacement);
      }
      return script === updated.script ? updated : { ...updated, script };
    });
    pushUndo(ids.length > 1 ? `Удаление ${ids.length} объектов` : "Удаление");
    commit({ ...current, objects }, { record: false });
    const fallback = replacementOf.get(primaryId || "") ?? null;
    setSelection(fallback ? [fallback] : objects[0] ? [objects[0].id] : []);
  };
  // Delete объявлен ниже горячих клавиш, поэтому обработчик берёт его через ref.
  deleteRef.current = deleteSelected;

  /** Дублирование: копируется поддерево каждого корня выборки, копии встают рядом. */
  const duplicateSelected = () => {
    const current = presetRef.current;
    const roots = selectionRoots(current.objects, selectionRef.current);
    if (!roots.length) return;
    const moving = new Set<string>();
    for (const root of roots) for (const id of subtreeIds(current.objects, [root])) moving.add(id);
    let pool = [...current.objects];
    const created: { source: RigObject; copy: RigObject }[] = [];
    for (const object of current.objects) {
      if (!moving.has(object.id)) continue;
      const id = uniqueId(pool, object.id);
      const copy: RigObject = {
        ...object,
        id,
        name: `${object.name} · копия`,
        base: { ...object.base },
        pivot: { ...object.pivot },
        // Контуры и точки маски копируются вглубь: правка копии не должна
        // менять оригинал.
        shape: object.shape
          ? { ...object.shape, items: object.shape.items.map((item) => ({ ...item, points: [...item.points] })) }
          : undefined,
        mask: object.mask ? { ...object.mask, points: [...object.mask.points] } : undefined,
        artMesh: object.artMesh ? structuredClone(object.artMesh) : undefined,
        artPose: object.artPose ? structuredClone(object.artPose) : undefined,
      };
      pool = [...pool, copy];
      created.push({ source: object, copy });
    }
    const bySource = new Map(created.map((entry) => [entry.source.id, entry.copy]));
    for (const entry of created) {
      if (entry.source.parentId && bySource.has(entry.source.parentId)) {
        entry.copy.parentId = bySource.get(entry.source.parentId)!.id;
      }
    }
    for (const root of roots) {
      const copy = bySource.get(root);
      if (copy) copy.base = { ...copy.base, x: copy.base.x + 24, y: copy.base.y + 24 };
    }
    const objects = [...current.objects, ...created.map((entry) => entry.copy)];
    commit({ ...current, objects }, { label: roots.length > 1 ? "Дублирование выделения" : "Дублирование" });
    setSelection(roots.map((root) => bySource.get(root)!.id));
  };

  /**
   * Вложение и открепление работают со всей выборкой сразу: раньше перетаскивание
   * нескольких строк в группу переносило только последний объект, потому что
   * каждый вызов коммитил из одного и того же старого пресета.
   */
  const reparent = (ids: string[], parentId: string | null) => {
    const current = presetRef.current;
    const moving = new Set(ids.filter((id) => id !== parentId));
    if (moving.size !== ids.length) {
      notify("Нельзя прикрепить объект к себе");
      return;
    }
    for (const id of moving) {
      if (parentId && isDescendant(current.objects, parentId, id)) {
        notify("Нельзя прикрепить объект к своему потомку");
        return;
      }
    }
    let changed = false;
    const objects = current.objects.map((object) => {
      if (!moving.has(object.id) || object.parentId === parentId) return object;
      changed = true;
      return setParent(object, parentId);
    });
    if (!changed) return;
    commit({ ...current, objects }, { label: parentId ? "Вложение в группу" : "Открепление от группы" });
  };

  const finishBrowserImport=(next:RigPreset,fileName:string,report:CompatibilityReport)=>{
    setBrowserImport(null);
    applyOpenedPreset(next,null);
    notify("Пресет загружен из файла");
    if(report.issues.length)setIncompatible({report,fileName,opened:true});
  };

  /** Загрузка файла через input — путь для браузерного режима разработки. */
  const importPreset = async (file: File | undefined) => {
    if (!file) return;
    try {
      const raw: unknown = JSON.parse(await file.text());
      const parsed = normalizePreset(raw);
      if (!parsed) {
        setIncompatible({ report: presetCompatibility(raw), fileName: file.name, opened: false });
        return;
      }
      // Файлы пресета распаковываются в хранилище: редактор работает со ссылками.
      const extracted = await externalizePreset(migrateDemoPreset(parsed));
      const report = presetCompatibility(raw);
      const missing=await missingBrowserAssetIds(extracted.preset);
      if(missing.length){setBrowserImport({preset:extracted.preset,fileName:file.name,report,missing});return;}
      finishBrowserImport(extracted.preset,file.name,report);
    } catch (reason) {
      if (explainOpenError(reason, file.name)) return;
      notify(reason instanceof Error ? reason.message : "Ошибка загрузки пресета");
    }
  };

  const linkedCommandContext=useMemo(()=>({preset,selection}),[preset,selection]);
  const renderTree=()=>(<TreePanel onOpenPanel={(kind,id)=>dockApi.current?.openReference(kind,id)}
          objects={preset.objects}
          selectedIds={selection}
          primaryId={primaryId}
          renamingId={renameId}
          onSelect={selectOnly}
          onToggleSelect={toggleSelection}
          onSelectRange={selectRange}
          onRename={renameObject}
          onRequestRename={requestRename}
          onRenameCancel={() => setRenameId(null)}
          onImport={() => fileInput.current?.click()}
          onAddText={addText}
          onAddShape={addShape}
          onAddLight={addLight}
          onAddGroup={() => {
            const current = presetRef.current;
            const id = uniqueId(current.objects, "group");
            const spot = groupSpot(current, selectionRef.current);
            const group = makeGroup(id, "Новая группа", spot.x, spot.y);
            const objects = parentNewObject([...current.objects, group], [group], selectionRef.current);
            commit({ ...current, objects }, { label: "Новая группа" });
            setSelection([id]);
          }}
          onDelete={deleteSelected}
          onDuplicate={duplicateSelected}
          onToggleVisibility={(id) => {
            const object = presetRef.current.objects.find((item) => item.id === id);
            if (!object) return;
            // Глаз гасит только собственный флаг enabled: видимость из скрипта не переписывается.
            updateObject(
              { ...object, enabled: object.enabled === false },
              { label: (object.enabled === false ? "Показать" : "Скрыть") + ` «${object.name}»` },
            );
          }}
          onReparent={reparent}
          onReorder={reorderSelected}
        />);
  const renderScene=(source:string)=>withSceneSource(<Scene projectGeneration={projectGeneration}
            preset={preset}
            frameRef={engine.frameRef}
            selectedIds={selection}
            primaryId={primaryId}
            tool={tool}
            showGrid={showGrid}
            preview={statePreview}
            ghosts={(paused || stopped) && ghosts}
            ghostPref={ghosts}
            onToggleGhosts={() => setGhosts((value) => !value)}
            onToggleGhost={(id) => {
              const object = presetRef.current.objects.find((item) => item.id === id);
              if (!object) return;
              updateObject(
                { ...object, enabled: object.enabled === false },
                { label: (object.enabled === false ? "Показать" : "Скрыть") + ` «${object.name}»` },
              );
            }}
            bounds={layout.showBounds}
            pivots={layout.showPivots}
            texts={engineTexts}
            colors={engineColors}
            onDropFiles={(files) => { void importFiles(files); }}
            artSelectionTool={artSelectionTool}
            onTool={chooseTool}
            onToggleGrid={() => setShowGrid(!showGrid)}
            onCycleBounds={() => setLayout((current) => ({ ...current, showBounds: nextGuideMode(current.showBounds) }))}
            onCyclePivots={() => setLayout((current) => ({ ...current, showPivots: nextGuideMode(current.showPivots) }))}
            onCanvasSize={(width, height) => {
              const current = presetRef.current;
              if (current.canvas.width === width && current.canvas.height === height) return;
              // Окно оверлея по умолчанию равно холсту, поэтому в пресете держим
              // размер оверлея тем же: его видит и ссылка для OBS, и окно захвата.
              const overlay = current.overlay;
              const nextOverlay = overlay && overlay.followCanvas !== false
                ? { ...overlay, followCanvas: true, width, height }
                : overlay;
              commit({ ...current, canvas: { width, height }, overlay: nextOverlay }, { label: `Холст ${width} × ${height}` });
              notify(`Холст: ${width} × ${height}`);
            }}
            onSelect={(id, mode) => {
              if (mode === "toggle") toggleSelection(id!);
              else if (mode === "add") { if (id) selectMany([id], "add"); }
              else selectOnly(id);
            }}
            onSelectMany={selectMany}
            onTransform={(id,base,frame)=>{
              setPreset(current=>{
                if(!base)return {...current,objects:current.objects.map(o=>o.id===id&&frame?{...o,transformFrame:frame}:o)};
                const original=(baseGesture.current?.objects??current.objects).find(o=>o.id===id);
                if(!original)return current;
                const baked=bakeBaseGesture(original,base,baseGesture.current?.frame??engine.frameRef.current);
                const objects=withBases(current.objects,[id],()=>baked.base).map(o=>o.id===id?{...o,baseBindings:baked.baseBindings}:o);
                return {...current,objects};
              });
            }}
            onDragStart={() => { baseGesture.current={objects:presetRef.current.objects,frame:engine.frameRef.current};setDragging(true); pushUndo("Перемещение"); }}
            onDragEnd={() => {baseGesture.current=null;setDragging(false);}}
            onDragObjects={(ids, initial: Record<string, BasePose>, delta) => {
              const source=baseGesture.current?.objects??presetRef.current.objects;
              let moved=source;
              for(const id of ids){
                const original=source.find(o=>o.id===id);if(!original||!initial[id])continue;
                const raw={...initial[id],x:initial[id].x+delta.x,y:initial[id].y+delta.y};
                const baked=bakeBaseGesture(original,raw,baseGesture.current?.frame??null);
                moved=withBases(moved,[id],()=>baked.base).map(o=>o.id===id?{...o,baseBindings:baked.baseBindings}:o);
              }
              const moving=new Set(subtreeIds(source,ids)),byId=new Map(moved.map(o=>[o.id,o]));
              setPreset(current=>({...current,objects:current.objects.map(o=>{
                const next=byId.get(o.id);return moving.has(o.id)&&next?{...o,base:next.base,baseBindings:next.baseBindings}:o;
              })}));
            }}
            onPivot={pivotObject}
            onArtMesh={artMeshObject}
            onArtTopology={artTopologyObject}
            onArtBatch={artBatchObjects}
            onArtPaste={artPasteObject}
            pen={pen}
            onPenPoints={penPoints}
            onPenDragEnd={endLiveEdit}
            onPenSmoothing={penSmoothing}
            onPenClosed={penClosed}
          />,source);
  const renderDetails=(panel:PanelInstance,active:boolean)=>{
    const live=panel.binding==='auto'?preset.objects.find(o=>o.id===primaryId)??null:preset.objects.find(o=>o.id===panel.binding)??null;
    if(live&&panel.binding!=='auto')pinnedObjects.current.set(panel.id,live);
    const selected=live??(panel.binding!=='auto'?pinnedObjects.current.get(panel.id)??null:null);
    const selectedObjects=panel.binding==='auto'?preset.objects.filter(o=>selection.includes(o.id)):selected?[selected]:[];
    return (<div className="dock-bound-view">{panel.binding!=='auto'&&<label className="dock-binding">{live?'Объект':'Объект удалён'}<ObjectTreePicker objects={preset.objects} value={live?.id??''} label="Объект закреплённой панели" onChange={binding=>setWorkspace(current=>({...current,panels:current.panels.map(p=>p.id===panel.id?{...p,binding}:p)}))}/></label>}<div style={{display:panel.binding!=='auto'&&!live?'none':'contents'}}><RightPanel active={active} panelTab={panel.kind as import("./components/RightPanel").Tab} onNavigate={kind=>dockApi.current?.open(kind)}
          selected={selected}
          selectedCount={selection.length}
          objects={preset.objects}
          globals={globalNames}
          globalScript={preset.globals}
          frame={engine.snapshot}
          frameRef={engine.frameRef}
          engineError={engine.error}
          inputs={moduleInputs.inputs}
          modules={preset.modules}
          audio={moduleInputs.audio}
          manual={moduleInputs.manual}
          auto={moduleInputs.auto}
          devices={moduleInputs.devices}
          monitors={moduleInputs.monitors}
          audioError={moduleInputs.error}
          onObjectScript={(script) => {
            if (!selected) return;
            // Скрипт — истина для маски: правку блока в редакторе переносим
            // в настройки объекта. Нет блока — маски у объекта нет.
            updateObject({ ...selected, script, mask: parseMaskBlock(script) ?? undefined });
          }}
          selectedObjects={selectedObjects}
          onBehaviour={updateScripts}
          onStates={updateStateScripts}
          onStatesQuiet={normalizeStateScripts}
          onBase={(base, id) => restoreBase(base, id)}
          onArtPose={(artPose,id)=>setPreset(current=>({...current,objects:current.objects.map(o=>o.id===id?{...o,artPose}:o)}))}
          ownsStatePreview={statePreviewSource===panel.id}
          onActivatePreview={()=>{setStatePreview(statePreviews.current.claim(panel.id));setStatePreviewSource(panel.id);}}
          onPreviewState={(preview, id) => previewState(preview, id,panel.id)}
          dragging={dragging}
          onText={updateTextObjects}
          onColors={updateColorObjects}
          onObject={(object) => updateObject(object)}
          pen={pen}
          onPen={startPen}
          onGlobalScript={(globals) => updateObjectScriptGlobals(globals)}
          onRenameGlobal={renameGlobalVariable}
          onModules={updateModules}
          onManual={moduleInputs.setManual}
          onInsertSnippet={insertEventSnippet}
          checkScript={engine.checkScript}
          onSelectObject={selectOnly}
          calibrate={moduleInputs.calibrate}
          cancelCalibration={moduleInputs.cancelCalibration}
          externalStatuses={moduleInputs.externalStatuses}
          onAuthorizeSource={moduleInputs.authorizeSource}
          onSignOutSource={moduleInputs.signOutSource}
          externalLogs={moduleInputs.externalLogs}
          onProbeSource={moduleInputs.probeSource}
          externalTexts={moduleInputs.externalTexts}
          externalPreviews={moduleInputs.externalPreviews}
          ambientObs={moduleInputs.ambientObs}
          onProbeAmbient={moduleInputs.probeAmbient}
          inspector={(
            <Inspector
              object={selected}
              selection={selectedObjects}
              objects={preset.objects}
              canvas={preset.canvas}
              frame={engine.snapshot}
              onChange={updateObject}
              onSelect={selectOnly}
              onToggleSelect={toggleSelection}
              onBaseValue={updateSelectedBaseValue}
              onBases={updateSelectedBases}
              onPivot={pivotObject}
              onOffset={offsetSelected}
              onLayer={setSelectedLayer}
              onVisible={setSelectedVisible}
              onDelete={deleteSelected}
              onDuplicate={duplicateSelected}
              pen={pen}
              onPen={startPen}
              environment={preset.environment}
              onEnvironment={setEnvironment}
            />
          )}
        /></div></div>);
  };

  // Библиотека модулей читается из папки modules при старте. Ждём её, иначе
  // первый кадр ушёл бы в ядро без входов и завалил диагностику именами.
  if (!library.ready) {
    return (
      <div className="app-loading">
        <span>YappyTuber<span>Plus</span></span>
        <small>Загрузка модулей…</small>
      </div>
    );
  }

  return (
    <div className="app-shell">
      <header className="topbar">
        <div className="brand"><div className="brand-mark"><Box size={19} /></div><div><b>YappyTuber<span>Plus</span></b><small>RIG STUDIO · MVP</small></div></div>
        {preferencesError&&<div role="alert" className="preference-error">{preferencesError}</div>}
        {settingsOpen&&<EditorSettingsDialog initialTab={settingsTab} value={preferences} onChange={setPreferences} onClose={()=>setSettingsOpen(false)}/>}
        {closePrompt&&<div className="dialog-backdrop"><section className="module-dialog editor-settings-dialog" role="dialog" aria-modal="true" aria-label="Несохранённые изменения"><h2>Сохранить изменения перед выходом?</h2><p>В файле есть несохранённые изменения. Восстановление сессии сохраняется отдельно при любом варианте выхода.</p><div className="dialog-actions"><button onClick={()=>void closeFlow.current?.accept(true)}>Сохранить и выйти</button><button onClick={()=>void closeFlow.current?.accept(false)}>Выйти без сохранения файла</button><button onClick={()=>closeFlow.current?.cancel()}>Отмена</button></div></section></div>}
        {fileError&&<div className="dialog-backdrop"><section className="module-dialog editor-settings-dialog" role="alertdialog" aria-modal="true" aria-label="Ошибка сохранения"><h2>Не удалось сохранить или закрыть проект</h2><p>{fileError}</p><button onClick={()=>setFileError(null)}>Закрыть</button></section></div>}
        <button className="button ghost" aria-label="Вид" onClick={()=>dockApi.current?.showView()}>Вид</button>
        <button className="button ghost" aria-label="Параметры" onClick={()=>{setSettingsTab('save');setSettingsOpen(true);}}>Параметры</button>
        <div className="topbar-divider" />
        <div className="preset-identity">
          <input
            value={preset.name}
            onChange={(event) => commit({ ...presetRef.current, name: event.target.value }, { label: "Имя пресета", coalesce: "preset-name" })}
          />
          <span>{preset.objects.length} объектов · v2</span>
        </div>
        <div className="history-actions">
          <button
            className="icon-button"
            title={`${historyState.undoLabel?`Отменить: ${historyState.undoLabel}`:"Отменить"} · ${commandLabel("undo")}`}
            disabled={!historyState.canUndo}
            onClick={undo}
          ><Undo2 size={16} /></button>
          <button
            className="icon-button"
            title={`${historyState.redoLabel?`Вернуть: ${historyState.redoLabel}`:"Вернуть"} · ${commandLabel("redo")}`}
            disabled={!historyState.canRedo}
            onClick={redo}
          ><Redo2 size={16} /></button>
        </div>
        <div className="topbar-spacer" />

        <div className="playback-controls">
          <button
            className={`icon-button playback ${paused ? "paused" : ""}`}
            title={`${paused?"Продолжить":"Пауза"} · ${commandLabel("pause")}`}
            onClick={togglePause}
          >
            {paused ? <Play size={16} /> : <Pause size={16} />}
          </button>
          <button
            className={`icon-button stop ${stopped ? "active" : ""}`}
            title={`Стоп: нейтральная поза для расстановки, состояние анимации сбрасывается · ${commandLabel("stop")}`}
            onClick={stopTimeline}
          >
            <Square size={13} fill={stopped ? "currentColor" : "none"} />
          </button>
        </div>
        <FpsControl
          mode={preset.runtime.fpsMode}
          limit={preset.runtime.fpsLimit}
          actual={engine.actualFps}
          onChange={(runtime) => commit({ ...presetRef.current, runtime }, { label: "Лимит FPS", coalesce: "fps" })}
        />
        <div className={`engine-status ${engine.status}`} title={engine.error || `${engine.backendLabel}: частота движка, не FPS интерфейса. Скорость сцены и время отрисовки — в счётчике работы.`}>
          <span /> <div><b>{engine.actualFps} FPS</b><small>{engine.backendLabel}</small></div>
        </div>
        <div className="topbar-actions">
          <button
            className={`icon-button overlay-button ${overlay.viewers.length ? "live" : ""}`}
            title={overlay.viewers.length ? `Оверлей подключён: ${overlay.viewers.length}` : "OBS-оверлей"}
            onClick={() => setOverlayOpen(true)}
          >
            <MonitorPlay size={16} />
            {overlay.viewers.length > 0 && <span className="overlay-badge">{overlay.viewers.length}</span>}
          </button>
          <button
            className="icon-button"
            title="Файлы объектов: хранилище картинок, видео и звука вне пресета"
            onClick={() => setFilesOpen(true)}
          >
            <HardDrive size={16} />
          </button>
          <button className="button secondary" title="Создать пустой пресет" onClick={newPreset}><FilePlus2 size={14} /> Создать</button>
          <button className="button secondary" title="Открыть файл пресета" onClick={() => void openFile()}><FolderOpen size={14} /> Открыть</button>
          <div className="split-button">
            <button className="button primary" title={`Сохранить файл · ${commandLabel("save")}`} onClick={() => void saveCurrent()}><Save size={14} /> Сохранить</button>
            <button className="button primary caret" title={`Сохранить как… · ${commandLabel("saveAs")}`} onClick={() => void saveCurrentAs()}><ChevronDown size={13} /></button>
          </div>
        </div>
      </header>

      <DockWorkspace historyActions={{undo,redo,save:()=>{void saveCurrent();},saveAs:()=>{void saveCurrentAs();}}} frameRef={engine.frameRef} commandContext={linkedCommandContext} value={workspace} onChange={setWorkspace} apiRef={dockApi} render={(panel,active)=>{
       if(panel.kind==='assistant'){
        const data=readAssistantProject(preset.assistant);
        const onAction=(action:AssistantChatAction)=>{const current=presetRef.current,parsed=readAssistantProject(current.assistant);if(parsed.kind==='unsupported')throw new Error('Неизвестные данные ассистента нельзя изменять.');const value=parsed.kind==='ready'?parsed.value:emptyAssistantProject();const next=action.type==='create'?createAssistantChat(value,{id:action.id,title:action.title,messages:[]}):action.type==='rename'?renameAssistantChat(value,action.id,action.title):action.type==='delete'?deleteAssistantChat(value,action.id):cancelAssistantTask(value,action.id);const updated={...current,assistant:next};presetRef.current=updated;setPreset(updated);};
        return <AssistantPanel onDiscover={()=>discoverAssistantModels(preferences.assistantConnection)} connection={preferences.assistantConnection} onConfigure={connection=>setPreferences(old=>({...old,assistantConnection:connection}))} data={data.kind==='ready'?data.value:null} unsupported={data.kind==='unsupported'} onAction={onAction}/>;
       }
       return panel.kind==='objects'?renderTree():panel.kind==='scene'?renderScene(panel.id):renderDetails(panel,active);
      }}/>


      <footer className="statusbar">
        <div className="status-left">
          <span className="status-file" title={presetPath || "Файл ещё не сохранён"}>
            <Save size={11} /> {fileNameOf(presetPath) || "файл не сохранён"}
            {savedAt ? ` · ${savedAt}` : ""}
          </span>
          {stopped && <span className="status-stopped"><Square size={10} fill="currentColor" /> стоп · расстановка</span>}
          <span className={`status-message ${engine.status}`}>
            {engine.status === "error" ? <X size={12} /> : engine.status === "ready" ? <Check size={12} /> : <Gauge size={12} />}
            {engine.status === "error" ? engine.error : engine.status === "ready" ? `Кадр #${engine.snapshot?.seq || 0} · ${engine.snapshot?.time.toFixed(1) || "0.0"} c` : "Компиляция Rust-ядра…"}
          </span>
          <WorkMeter />
          <PerformanceTest stress={dockStressRunner(()=>dockApi.current)} context={()=>({
            version:versionString(),build:{commit:buildInfo?.commit??null,dirty:buildInfo?.dirty??null,builtAt:buildInfo?.builtAt??null},
            backend:engine.backendLabel,engineStatus:engine.status,
            mode:stopped?"stopped":paused?"paused":"playing",runtime:preset.runtime,
            modules:preset.modules.length,diagnostics:engine.snapshot?.diagnostics.length??0,
            scene:{canvas:preset.canvas,objects:preset.objects.length,
              kinds:preset.objects.reduce<Record<string,number>>((counts,o)=>{counts[o.kind]=(counts[o.kind]??0)+1;return counts;},{}),
              meshes:preset.objects.filter(o=>o.artMesh).length,masks:preset.objects.filter(o=>o.mask).length},
            overlayViewers:overlay.viewers.length,tool,ghosts,bounds:layout.showBounds,pivots:layout.showPivots,
          })} />
        </div>
        <div className="status-right">
          <button onClick={() => setOverlayOpen(true)} className={overlay.viewers.length ? "overlay-live" : undefined}><MonitorPlay size={12} /> Оверлей{overlay.viewers.length ? ` · ${overlay.viewers.length}` : ""}</button>
          <button onClick={() => { commit(createDemoPreset(), { label: "Демо-риг" }); setSelection(["head"]); notify("Демо-риг восстановлен · Ctrl+Z для отмены"); }}><RotateCcw size={12} /> Демо</button>
          <span>{primaryId ? `${primaryId}${selection.length > 1 ? ` +${selection.length - 1}` : ""}` : "—"}</span><span>Windows · Tauri 2</span>
          {/* Пресет новее сборки: часть настроек ему неизвестна — говорим сразу,
              а не после того, как сохранение их потеряет. */}
          {presetOutdated && <span className="status-warn" title={presetOutdated}><TriangleAlert size={11} /> пресет новее</span>}
          {/* Оверлей другой сборки: страница источника в OBS кэшируется и
              остаётся от прошлого раза — кадры молча перестают обновляться. */}
          {overlay.staleViewers.length > 0 && (
            <span className="status-warn" title="Оверлей говорит на другом протоколе (мост): перезагрузите страницу источника в OBS">
              <TriangleAlert size={11} /> оверлей старой сборки
            </span>
          )}
          {/* Совместимость ядра: плашка горит, только когда числа расходятся по
              существу — сцена просит больше, чем ядро умеет, или ядро удалило
              то, чем сцена пользуется. Просто «другое поколение» молчит. */}
          {modulesNote && <span className="status-warn" title={modulesNote}><TriangleAlert size={11} /> модули</span>}
          {coreBadge && <span className="status-warn" title={coreNote ?? ""}><TriangleAlert size={11} /> ядро</span>}
          {/* Паспорт версии: релиз и поколение ядра видны сразу, остальные
              слоты — в подсказке, а клик копирует машинную запись целиком. */}
          <button
            className="status-version"
            title={`${versionTitle()}\nСцена: ей нужно ядро ${sceneNeeds} — ${needsReason(needsReportData)}`
              + `${fileNeeds > sceneNeeds ? `\nФайл записан сборкой с ядром ${fileNeeds}: после сохранения требование станет ${sceneNeeds}` : ""}`
              + `${buildInfoLine(buildInfo) ? `\n${buildInfoLine(buildInfo)}` : ""}`}
            onClick={() => {
              const identity=`${versionString()} · ${buildCommitLabel(buildInfo)}`;
              void navigator.clipboard?.writeText(identity)
                .then(() => notify(`Скопировано: ${identity}`, 5000))
                .catch(() => notify(`${identity} · ${versionLabel()}`, 6000));
            }}
          >
            <b>{versionShort()}</b>
            <span className="build-commit">{buildCommitLabel(buildInfo)}</span>
            {/* «Нужно N» — минимум для сцены, а не требование к человеку. Галочка
                показывает, что ядро его перекрывает: обновлять нечего. */}
            <span>
              ядро {engine.core ?? "—"} · нужно {sceneNeeds}
              {engine.core != null && sceneNeeds <= engine.core ? " ✓" : ""}
            </span>
          </button>
          <button
            className="status-check"
            title="Проверить обновления"
            onClick={() => void checkUpdates(true)}
          ><RefreshCw size={11} /></button>
        </div>
      </footer>

      <input
        ref={fileInput}
        type="file"
        accept=".png,.jpg,.jpeg,.webp,.gif,.apng,.avif,.mp4,.webm,.mov,.mkv,.m4v,.mp3,.wav,.ogg,.m4a,.flac,.opus,.aac,image/*,video/*,audio/*"
        multiple
        hidden
        onChange={(event) => { void importFiles(event.target.files); event.target.value = ""; }}
      />
      <input ref={presetInput} type="file" accept=".json,.yappy.json,application/json" hidden onChange={(event) => { void importPreset(event.target.files?.[0]); event.target.value = ""; }} />
      {browserImport&&<BrowserPresetAssetsDialog preset={browserImport.preset} fileName={browserImport.fileName} missing={browserImport.missing} onOpen={()=>finishBrowserImport(browserImport.preset,browserImport.fileName,browserImport.report)} onCancel={()=>setBrowserImport(null)}/>}
      {pending && <ModuleApplyDialog
        modules={pending.preset.modules}
        onApply={() => resolvePending("apply")}
        onKeep={() => resolvePending("keep")}
        onDisable={() => resolvePending("disable")}
      />}
      {updateOffer && <UpdateDialog
        manifest={updateOffer.manifest}
        refresh={updateOffer.kind === "refresh"}
        changedFiles={[...updateOffer.diff.changed, ...updateOffer.diff.added]}
        removedFiles={updateOffer.diff.removed}
        issues={updateOffer.issues}
        channel={updateOffer.channel}
        needsSave={!presetPath || savedPresetRef.current !== preset}
        onSave={async () => { await saveCurrent(); }}
        onInstall={installUpdate}
        onLater={() => setUpdateOffer(null)}
        onSkipVersion={() => { skipUpdate(skipKey(updateOffer.manifest)); setUpdateOffer(null); }}
        onClose={() => setUpdateOffer(null)}
      />}
      {incompatible && <PresetIncompatibleDialog
        report={incompatible.report}
        fileName={incompatible.fileName}
        opened={incompatible.opened}
        onClose={() => setIncompatible(null)}
      />}
      {filesOpen && <FilesDialog
        usedIds={usedAssetIds}
        keepIds={keepAssetIds}
        onClose={() => setFilesOpen(false)}
        onNotify={notify}
      />}
      {overlayOpen && <OverlayDialog
        config={overlayConfig}
        canvas={preset.canvas}
        viewers={overlay.viewers}
        transport={overlay.transport}
        stats={overlay.transportStats}
        bridgeReady={overlay.bridgeReady}
        bridgeUrl={overlay.bridgeUrl}
        windowControl={overlay.windowControl}
        onWindowControl={overlay.setWindowControl}
        transportParam={new URLSearchParams(window.location.search).get("transport") || undefined}
        onChange={(patch) => commit({ ...presetRef.current, overlay: { ...(presetRef.current.overlay || overlayConfig), ...patch } }, false)}
        onClose={() => setOverlayOpen(false)}
        onNotify={notify}
      />}
      {editMenu && (
        <ContextMenu
          x={editMenu.x}
          y={editMenu.y}
          onClose={() => setEditMenu(null)}
          items={fieldMenu(editMenu.field)}
        />
      )}
      {toast && <div className="toast"><ImagePlus size={15} />{toast}</div>}
      <div className="mobile-warning">Для работы с ригом откройте редактор на широком экране.</div>
    </div>
  );

  /**
   * Меню над полем ввода: браузерное меню мы погасили, поэтому четыре самые
   * нужные команды возвращаем сами. Работают через буфер обмена системы, а
   * значение поля ставится нативным сеттером — иначе React не заметит правку.
   */
  function fieldMenu(field: HTMLInputElement | HTMLTextAreaElement): ContextMenuItem[] {
    const { start, end } = selectionOf(field);
    const selected = end > start;
    const insert = (text: string) => {
      const value = field.value.slice(0, start) + text + field.value.slice(end);
      setFieldValue(field, value);
      const caret = start + text.length;
      field.setSelectionRange(caret, caret);
    };
    return [
      {
        label: "Вырезать",
        hint: "Ctrl+X",
        disabled: !selected,
        onSelect: () => {
          void clipboardWrite(field.value.slice(start, end));
          insert("");
        },
      },
      {
        label: "Копировать",
        hint: "Ctrl+C",
        disabled: !selected,
        onSelect: () => { void clipboardWrite(field.value.slice(start, end)); },
      },
      {
        label: "Вставить",
        hint: "Ctrl+V",
        onSelect: () => { void clipboardRead().then((text) => { if (text) insert(text); }); },
      },
      {
        label: "Выделить всё",
        hint: "Ctrl+A",
        disabled: !field.value.length,
        onSelect: () => field.select(),
      },
    ];
  }

  function updateObjectScriptGlobals(globals: string) {
    // Функциональная форма: рядом может лежать вторая правка того же кадра
    // (переименование переменной в объектах), и брать пресет из ссылки значило
    // бы затереть её — ссылка обновляется только на следующем рендере.
    commit((current) => ({ ...current, globals }));
  }

  /**
   * Глобальную переменную переименовали в `globals.rig` — то же имя обновляем в
   * скриптах всех объектов: глобальная переменная видна всем, и оставленное
   * старое имя в чужой формуле стало бы «неизвестным именем» (то есть нулём).
   *
   * Объект со **своей** переменной того же имени пропускается: внутри него имя
   * означает своё, и глобальное к нему отношения не имеет. Пропущенные
   * возвращаются отчётом — редактор покажет их строкой под скриптом, чтобы
   * молчаливого пропуска не было.
   */
  function renameGlobalVariable(from: string, to: string): { objects: number; skipped: string[] } {
    const report = renameGlobalInObjects(presetRef.current.objects, from, to).report;
    const environmentRename=presetRef.current.environment?.levelSource===from;
    const moduleRename=presetRef.current.modules.some(m=>Object.values(m.configBindings??{}).includes(from));
    if (report.objects === 0&&!environmentRename&&!moduleRename) return report;
    // Функциональная форма — по той же причине: правка глобального скрипта
    // приходит своим коммитом и не должна затирать объекты (и наоборот).
    commit(
      (current) => ({ ...current, objects: renameGlobalInObjects(current.objects, from, to).objects,modules:renameModuleConfigGlobal(current.modules,from,to),
        ...(current.environment?.levelSource===from?{environment:{...current.environment,levelSource:to}}:{}) }),
      { label: "Переименование переменной" },
    );
    return report;
  }

  /**
   * Вставка готового блока события из панели входов: в скрипт выбранного
   * объекта, а если ничего не выбрано — в глобальный скрипт.
   */
  function insertEventSnippet(snippet: string) {
    if (selected) {
      updateObject({ ...selected, script: appendSnippet(selected.script, snippet) }, { label: "Вставка события" });
    } else {
      updateObjectScriptGlobals(appendSnippet(presetRef.current.globals, snippet));
    }
  }
}

function FpsControl({ mode, limit, actual, onChange }: {
  mode: "limited" | "display"; limit: number; actual: number;
  onChange: (runtime: RigPreset["runtime"]) => void;
}) {
  const [draft, setDraft] = useState(String(limit));
  useEffect(() => setDraft(String(limit)), [limit]);
  const apply = () => {
    const value = Number(draft);
    if (Number.isInteger(value) && value >= 1 && value <= 240) onChange({ fpsMode: mode, fpsLimit: value });
    else setDraft(String(limit));
  };
  return (
    <div className="fps-control" title={`Фактически: ${actual} FPS`}>
      <div className="segmented">
        <button className={mode === "limited" ? "active" : ""} onClick={() => onChange({ fpsMode: "limited", fpsLimit: limit })}>Лимит</button>
        <button className={mode === "display" ? "active" : ""} onClick={() => onChange({ fpsMode: "display", fpsLimit: limit })}>Экран</button>
      </div>
      <label className={mode === "display" ? "disabled" : ""} title="Лимит кадров в секунду: 1–240, применяется по Enter">
        <input
          type="number"
          min="1"
          max="240"
          value={draft}
          disabled={mode === "display"}
          onChange={(event) => setDraft(event.target.value)}
          onBlur={apply}
          onKeyDown={(event) => { if (event.key === "Enter") event.currentTarget.blur(); }}
        />
        <span>FPS</span>
      </label>
    </div>
  );
}

/** Выделение в поле ввода: границы текущей отметки. */
function selectionOf(field: HTMLInputElement | HTMLTextAreaElement): { start: number; end: number } {
  const start = field.selectionStart ?? 0;
  return { start, end: field.selectionEnd ?? start };
}

/**
 * Значение поля так, как его увидит React: нативный сеттер плюс `input`.
 * Прямая запись в `field.value` оставила бы состояние компонента прежним.
 */
function setFieldValue(field: HTMLInputElement | HTMLTextAreaElement, value: string) {
  const proto = field instanceof HTMLTextAreaElement
    ? HTMLTextAreaElement.prototype
    : HTMLInputElement.prototype;
  Object.getOwnPropertyDescriptor(proto, "value")?.set?.call(field, value);
  field.dispatchEvent(new Event("input", { bubbles: true }));
}

/** Буфер обмена системы; в нативном окне может быть недоступен — молча. */
async function clipboardWrite(text: string) {
  try { await navigator.clipboard.writeText(text); } catch { /* нет доступа */ }
}

async function clipboardRead(): Promise<string> {
  try { return await navigator.clipboard.readText(); } catch { return ""; }
}

/** Совпадают ли наборы модулей по именам и типам (настройки устройств не важны). */
function sameModules(a: ModuleInstance[], b: ModuleInstance[]): boolean {
  if (a.length !== b.length) return false;
  const key = (module: ModuleInstance) => `${module.name}:${module.type}`;
  const left = a.map(key).sort();
  const right = b.map(key).sort();
  return left.every((value, index) => value === right[index]);
}
