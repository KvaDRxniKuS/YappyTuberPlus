import {ParameterSources} from "./ParamPicker";
import {paramGroups} from "../engine/paramNames";
import {localNames} from "../engine/rename";
import type {ArtOffsets} from "../engine/artDeformation";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { Blocks, Braces, ChevronRight, CircleAlert, Crosshair, Gauge, Globe2, Layers, Shapes, SlidersHorizontal, Spline } from "lucide-react";
import type { InputValues, ModuleInstance, RigFrame, RigObject } from "../types";
import type { StatePreview } from "../engine/states";
import type { AudioFrame, DeviceOption } from "../modules/audio";
import { ScriptEditor } from "./ScriptEditor";
import { moduleConstants } from "../modules/presets";
import { InputsPanel } from "./InputsPanel";
import { BehaviourPanel } from "./BehaviourPanel";
import { StatesPanel } from "./StatesPanel";
import { ModulesPanel } from "./ModulesPanel";
import { ShapePanel } from "./ShapePanel";
import type { MonitorOption } from "../modules/pointer";
import { moduleInputs as moduleInputKeys } from "../modules/values";
import type { CalibrationApi } from "./VisemeCalibration";
import type { ExternalLogEntry, ExternalStatus, ExternalTextLine } from "../modules/sources";
import type { ObsModuleInfo } from "../hooks/useAmbientSample";
import type { ScriptCheck, ScriptScope } from "../engine/scripts";
import {
  diagnosticName, diagnosticPlace, eventNames, scopeTitle,
} from "../engine/scripts";

interface RightPanelProps {
  selected: RigObject | null;
  /** Сколько всего объектов выделено — скрипт показывается для основного. */
  selectedCount: number;
  objects: RigObject[];
  globals: string[];
  globalScript: string;
  frame: RigFrame | null;
  frameRef?:import("react").RefObject<RigFrame|null>;
  engineError: string | null;
  inputs: InputValues;
  modules: ModuleInstance[];
  audio: Record<string, AudioFrame>;
  manual: Record<string, number>;
  auto: Record<string, number>;
  devices: DeviceOption[];
  /** Мониторы для модуля мыши. */
  monitors?: MonitorOption[];
  audioError: string | null;
  onObjectScript: (script: string) => void;
  /** Пресет поведения: пишет блоки формул в скрипты выделенных объектов. */
  onBehaviour: (scripts: Record<string, string>) => void;
  /** Состояния: блок `# states` в скрипте объекта. */
  onStates?: (scripts: Record<string, string>) => void;
  /** Дописать в блок служебные строки — без шага истории. */
  onStatesQuiet?: (scripts: Record<string, string>) => void;
  /** Базовая поза выделения: нужна записи позы — она возвращает объект на место. */
  onBase?: (patch: Partial<RigObject["base"]>, objectId: string) => void;
  /** Сетка объекта после записи точек в ключ — возврат базы без шага истории. */
  onArtPose?:(pose:ArtOffsets,objectId:string)=>void;
  /** Предпросмотр состояния: двигает базу без шага истории. */
  /** Предпросмотр состояний — только отрисовка; `null` снимает его. */
  onPreviewState?: (preview: StatePreview | null, objectId: string) => void;
  /** Идёт перетаскивание на сцене: запись позы ждёт конца жеста. */
  dragging?: boolean;
  /** Настройки текста (шрифт, оформление, источник) у выделенных объектов. */
  onText: (objects: RigObject[]) => void;
  /** Привязка цветов объекта к каналам модулей: один шаг истории на всю пачку. */
  onColors: (objects: RigObject[]) => void;
  /** Правка объекта целиком: контуры фигуры пишутся этой вкладкой. */
  onObject: (object: RigObject) => void;
  /** Перо: какой контур фигуры рисуется на сцене. */
  pen?: { objectId: string; itemId: string } | null;
  onPen?: (pen: { objectId: string; itemId: string } | null) => void;
  /** Выделение целиком: поведение правится сразу у всех. */
  selectedObjects: RigObject[];
  onGlobalScript: (script: string) => void;
  /**
   * Глобальная переменная переименована: обновить скрипты объектов. Отчёт —
   * сколько обновлено и кого пропустили (там своя переменная с тем же именем).
   */
  onRenameGlobal?: (from: string, to: string) => { objects: number; skipped: string[] };
  onModules: (modules: ModuleInstance[], label?: string) => void;
  onManual: (key: string, value: number) => void;
  /** Вставка готового блока события в скрипт. */
  onInsertSnippet: (snippet: string) => void;
  /** Проверка скрипта в ядре: подсветка ошибки. */
  checkScript?: ScriptCheck;
  /** Выбрать объект: переход к строке чужого скрипта из ошибки. */
  onSelectObject?: (id: string) => void;
  calibrate: CalibrationApi["calibrate"];
  cancelCalibration: CalibrationApi["cancelCalibration"];
  /** Состояние внешних источников: видно в карточке модуля. */
  externalStatuses?: Record<string, ExternalStatus>;
  /** Вход в Twitch из карточки внешнего источника. */
  onAuthorizeSource?: (name: string) => void;
  onSignOutSource?: (name: string) => void;
  /** Журнал источников и проверка соединения. */
  externalLogs?: Record<string, ExternalLogEntry[]>;
  onProbeSource?: (name: string) => Promise<string>;
  /** Последние тексты источников (чат): видны во «Входах». */
  externalTexts?: Record<string, ExternalTextLine[]>;
  /** Последний кадр трекеров лица: живая таблица полей в карточке модуля. */
  externalPreviews?: Record<string, Record<string, number>>;
  /** OBS у модулей «Свет из экрана»: состояние и списки сцен/источников. */
  ambientObs?: Record<string, ObsModuleInfo>;
  onProbeAmbient?: (name: string) => void;
  /**
   * Инспектор объекта — готовая панель параметров.
   *
   * Раньше он жил под сценой и отнимал у неё половину высоты. Параметры нужны
   * на каждой правке, поэтому он стал вкладкой рядом со скриптом: сцена
   * занимает весь центр, а инспектор — своё место в правой колонке.
   */
  inspector?: ReactNode;
}

/**
 * Порядок вкладок: сначала то, чем пользуются каждый день (поведение, фигура,
 * входы, модули), в конце — сложное (скрипт объекта и глобальный скрипт).
 * «Фигура» появляется только у объекта-фигуры и стоит второй: её контуры
 * правят почти так же часто, как поведение.
 */
type Tab = "behaviour" | "states" | "parameters" | "inputs" | "modules" | "object" | "shape" | "globals";

export function RightPanel(props: RightPanelProps) {
  const [tab, setTab] = useState<Tab>("behaviour");
  // Смена выделения не выбивает из «Входов», «Модулей» и «Поведения»:
  // там как раз удобно переключать объекты подряд.
  const isShape = props.selected?.kind === "shape";
  useEffect(() => {
    setTab((current) => {
      // Вкладка фигуры есть только у фигуры: у остальных объектов она не
      // должна висеть пустой.
      if (current === "shape" && props.selected?.kind !== "shape") return "object";
      return current;
    });
  }, [props.selected?.id, props.selected?.kind]);
  // Смена выделения не выбивает из «Входов», «Модулей», «Поведения» и
  // «Фигуры»: там как раз удобно переключать объекты подряд.
  useEffect(() => {
    setTab((current) => (current === "behaviour" || current === "states" || current === "parameters"
      || current === "inputs" || current === "modules" || current === "shape" ? current : "object"));
  }, [props.selected?.id]);
  // Значения кадра — свёрнутая секция: скрипт забирает всю высоту колонки,
  // а кадр открывается по клику и не висит пустой третью экрана.
  const [valuesOpen, setValuesOpen] = useState(false);
  /**
   * Предупреждения — такая же свёрнутая секция, только своя.
   *
   * Раньше они висели под «Значениями кадра» без возможности свернуть: пять
   * сообщений от одной формулы отнимали у скрипта треть колонки до конца
   * сессии. Теперь это отдельный блок с числом в заголовке, и он раскрывается
   * сам **только на новое сообщение** — та же ошибка из кадра в кадр его не
   * дёргает, поэтому свернуть не мешает.
   */
  const [warningsOpen, setWarningsOpen] = useState(false);
  /**
   * Переход «из входов в настройки модуля»: вкладка переключается, а карточка
   * раскрывается и подсвечивается. Номер перехода нужен, чтобы повторный клик
   * по тому же модулю тоже срабатывал.
   */
  const [focusModule, setFocusModule] = useState<{ name: string; nonce: number } | null>(null);
  const openModule = (name: string) => {
    setTab("modules");
    setFocusModule({ name, nonce: Date.now() });
  };
  // Переход одноразовый: подсветка отработала — заявку снимаем, иначе возврат
  // на вкладку «Модули» снова мигал бы той же карточкой.
  useEffect(() => {
    if (!focusModule) return;
    const timer = window.setTimeout(() => setFocusModule(null), 2600);
    return () => window.clearTimeout(timer);
  }, [focusModule]);
  const editorValue = tab === "globals" ? props.globalScript : props.selected?.script || "";
  // Области, о которых может говорить диагностика: `глобальные` и объекты.
  // Список сверяется с сообщением, поэтому «вызов 'clap'» за объект не сойдёт.
  const scopes = ["globals", ...props.objects.map((object) => object.id)];
  // Подписи входов — для подсказки события: `on twitch.chat.change` показывает,
  // что это «Сообщений». Считаются один раз на рендер панели.
  const inputLabels = Object.fromEntries(
    props.modules.flatMap((module) => moduleInputKeys(module).map((item) => [item.key, item.spec.label])),
  );
  const editorKey = tab === "globals" ? "globals" : props.selected?.id || "empty";
  // Куда перейти по клику на ошибку: область и строку. `nonce` нужен, чтобы
  // повторный клик по той же строке снова подсветил её, а не промолчал.
  const [reveal, setReveal] = useState<{
    scope: string; line: number; nonce: number; name?: string;
  } | null>(null);
  // Переход — событие, а не состояние: после показа строку снимаем, чтобы
  // возвращение на эту вкладку через минуту не подсвечивало её снова.
  useEffect(() => {
    if (!reveal) return;
    const timer = window.setTimeout(() => setReveal(null), 2000);
    return () => window.clearTimeout(timer);
  }, [reveal]);
  // Имя едет вместе с переходом: в чужом скрипте подсвечиваются все его
  // вхождения — от объявления до вызовов.
  const openIssue = (scope: string, line: number, name?: string) => {
    // `globals` — глобальный скрипт, остальное — id объекта. Сначала переключаем
    // область, потом просим редактор прокрутиться: он уже будет с нужным текстом.
    if (scope === "globals") {
      setTab("globals");
    } else if (props.objects.some((object) => object.id === scope)) {
      props.onSelectObject?.(scope);
      setTab("object");
    }
    // Без номера строки переходим только в область: подсвечивать нечего.
    if (line > 0) setReveal({ scope, line, nonce: Date.now(), name });
  };
  // Проверка видит соседние области: конфликт имён — это всегда две строки,
  // своя и чужая. `scope` пустой у глобального скрипта: тогда ядро смотрит,
  // не заняли ли глобальное имя в скриптах объектов.
  const checkScope: ScriptScope = {
    ...(tab === "globals" || !props.selected ? {} : { scope: props.selected.id }),
    globals: props.globalScript,
    objects: props.objects.map((object) => ({ id: object.id, script: object.script })),
  };
  const dynamic = props.selected ? props.frame?.objects[props.selected.id] : null;
  // Сообщения кадра и ошибка движка — один список: и то и другое человек читает
  // как «что не так со сценой».
  const diagnostics = props.frame?.diagnostics ?? [];
  const warningCount = diagnostics.length + (props.engineError ? 1 : 0);
  // Отпечаток набора: пока он тот же, блок не переоткрывается после сворачивания.
  const warningKey = `${props.engineError ?? ""}\n${diagnostics.join("\n")}`;
  useEffect(() => {
    if (!warningKey.trim()) {
      setWarningsOpen(false);
      return;
    }
    setWarningsOpen(true);
  }, [warningKey]);

  // Catalogs depend on authored data, not the 120 ms runtime snapshot.
  const catalogs=useMemo(()=>{
    const globals=localNames(props.globalScript);
    const locals=props.objects.map(o=>({id:o.id,names:localNames(o.script)}));
    const shared=paramGroups({modules:props.modules,globals});
    return {
      modules:[...shared,{title:"Локальные",category:"locals" as const,items:locals.flatMap(o=>o.names.map(name=>({name:`${o.id}.${name}`})))}],
      behaviour:[...shared,{title:"Локальные",category:"locals" as const,items:locals.flatMap(o=>o.names.map(name=>({name:o.id===props.selected?.id?name:`${o.id}.${name}`})))}],
      variables:[...globals,...locals.flatMap(o=>o.names.map(name=>`${o.id}.${name}`))],
      parameters:[...globals,...locals.flatMap(o=>o.names.map(name=>o.id===props.selected?.id?name:`${o.id}.${name}`))],
    };
  },[props.modules,props.globalScript,props.objects,props.selected?.id]);
  return (
    <ParameterSources.Provider value={catalogs.modules}><aside className="right-panel panel-surface">
      <div className="right-tabs">
        <button className={tab === "behaviour" ? "active" : ""} onClick={() => setTab("behaviour")}><Spline size={14} /> Поведение</button>
        {/* «Состояния» — сразу за поведением: это тоже сборка рига из формул,
            и они правятся вместе. */}
        <button className={tab === "states" ? "active" : ""} onClick={() => setTab("states")}><Layers size={14} /> Состояния</button>
        {/* Параметры — третья: позиция, размер, слой и материал нужны не реже,
            а сцена теперь занимает весь центр. */}
        <button className={tab === "parameters" ? "active" : ""} onClick={() => setTab("parameters")}><Crosshair size={14} /> Параметры</button>
        {/* «Фигура» стоит сразу после «Поведения»: у фигуры это вторая по
            частоте правка, а вкладка есть только у неё. */}
        {isShape && (
          <button className={tab === "shape" ? "active" : ""} onClick={() => setTab("shape")}><Shapes size={14} /> Фигура</button>
        )}
        <button className={tab === "inputs" ? "active" : ""} onClick={() => setTab("inputs")}><SlidersHorizontal size={14} /> Входы</button>
        <button className={tab === "modules" ? "active" : ""} onClick={() => setTab("modules")}><Blocks size={14} /> Модули</button>
        <button className={tab === "object" ? "active" : ""} onClick={() => setTab("object")}><Braces size={14} /> Объект</button>
        <button className={tab === "globals" ? "active" : ""} onClick={() => setTab("globals")}><Globe2 size={14} /> Глобальные</button>
      </div>

      {tab === "parameters" ? (
        <div className="inspector-slot">{props.inspector}</div>
      ) : tab === "behaviour" ? (
        <ParameterSources.Provider value={catalogs.behaviour}><BehaviourPanel parameters={catalogs.parameters}
          object={props.selected}
          selection={props.selectedObjects}
          onChange={props.onBehaviour}
          onText={props.onText}
          onColors={props.onColors}
          modules={props.modules}
        /></ParameterSources.Provider>
      ) : tab === "states" ? (
        <StatesPanel
          object={props.selected}
          frame={props.frame}
          inputs={props.inputs}
          modules={props.modules}
          globals={props.globals}
          onChange={props.onStates ?? props.onBehaviour}
          onNormalize={props.onStatesQuiet}
          onBase={props.onBase}
          onArtPose={props.onArtPose}
          onPreviewState={props.onPreviewState}
          dragging={props.dragging}
        />
      ) : tab === "shape" ? (
        <ShapePanel
          object={props.selected}
          frame={props.frame}
          pen={props.pen ?? null}
          onPen={props.onPen ?? (() => {})}
          onChange={props.onObject}
        />
      ) : tab === "modules" ? (
        <ModulesPanel frame={props.frame} frameRef={props.frameRef}
          modules={props.modules}
          physicsVariables={catalogs.variables}
          devices={props.devices}
          monitors={props.monitors}
          error={props.audioError}
          onChange={props.onModules}
          focus={focusModule}
          externalStatuses={props.externalStatuses}
          onAuthorizeSource={props.onAuthorizeSource}
          onSignOutSource={props.onSignOutSource}
          externalLogs={props.externalLogs}
          onProbeSource={props.onProbeSource}
          externalPreviews={props.externalPreviews}
          ambientObs={props.ambientObs}
          onProbeAmbient={props.onProbeAmbient}
          calibrate={props.calibrate}
          cancelCalibration={props.cancelCalibration}
        />
      ) : tab === "inputs" ? (
        <InputsPanel
          modules={props.modules}
          inputs={props.inputs}
          audio={props.audio}
          manual={props.manual}
          auto={props.auto}
          error={props.audioError}
          frame={props.frame}
          onManual={props.onManual}
          onModules={props.onModules}
          onInsertSnippet={props.onInsertSnippet}
          onOpenModule={openModule}
          texts={props.externalTexts}
          calibrate={props.calibrate}
          cancelCalibration={props.cancelCalibration}
        />
      ) : <>
        <div className="script-workspace">
          <div className="script-caption">
            <span>
              {tab === "globals" ? "globals.rig" : `${props.selected?.id || "object"}.rig`}
              {tab === "object" && props.selectedCount > 1 && <b className="script-multi"> +{props.selectedCount - 1}</b>}
            </span>
            <span className="autosave-note">авто · 420 мс</span>
          </div>
          {(tab === "globals" || props.selected) ? <ScriptEditor
            key={editorKey}
            value={editorValue}
            objectIds={props.objects.map((object) => object.id)}
            globals={props.globals}
            moduleInputs={props.modules.flatMap((module) => moduleInputKeys(module).map((item) => item.key))}
            moduleInputLabels={inputLabels}
            events={[...new Set([
              ...eventNames(props.globalScript),
              ...eventNames(editorValue),
            ])]}
            constants={Object.keys(moduleConstants(props.modules))}
            checkScope={checkScope}
            onCheck={props.checkScript}
            reveal={reveal?.scope === editorKey ? reveal : undefined}
            onOpenIssue={openIssue}
            onRenameGlobal={props.onRenameGlobal}
            onApply={tab === "globals" ? props.onGlobalScript : props.onObjectScript}
          /> : <div className="empty-state"><Braces size={24} /><p>Выберите объект для редактирования скрипта</p></div>}
        </div>
        {/* Предупреждения — отдельная секция рядом со значениями кадра: она
            появляется только когда есть о чём сказать, а число в заголовке
            видно и в свёрнутом виде. */}
        {warningCount > 0 && (
          <div className={`runtime-panel warnings-panel ${warningsOpen ? "open" : ""}`}>
            <button
              className="runtime-heading"
              onClick={() => setWarningsOpen(!warningsOpen)}
              aria-expanded={warningsOpen}
              title={warningsOpen ? "Свернуть предупреждения" : "Показать предупреждения"}
            >
              <ChevronRight className="runtime-chevron" size={13} />
              <CircleAlert size={13} /><span>Предупреждения</span>
              <small>{warningCount}</small>
            </button>
            {warningsOpen && (
              <div className="runtime-diagnostics">
                {props.engineError && <div className="diagnostic error"><CircleAlert size={14} /><span>{props.engineError}</span></div>}
                {diagnostics.map((message, index) => {
                  // Диагностика кадра — тоже ошибка в конкретной строке: переход
                  // к ней экономит поиск объекта руками.
                  const place = diagnosticPlace(message, scopes);
                  const name = diagnosticName(message);
                  return (
                    <div className="diagnostic" key={`${index}-${message}`}>
                      <CircleAlert size={13} />
                      <span>{message}</span>
                      {place && (
                        <button
                          type="button"
                          className="diagnostic-jump"
                          title={place.line
                            ? `Показать ${scopeTitle(place.scope)}, строка ${place.line}`
                            : `Открыть ${scopeTitle(place.scope)}`}
                          onClick={() => openIssue(place.scope, place.line ?? 0, name ?? undefined)}
                        >
                          <ChevronRight size={11} />
                          {scopeTitle(place.scope)}{place.line ? `:${place.line}` : ""}
                        </button>
                      )}
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        )}
        <div className={`runtime-panel ${valuesOpen ? "open" : ""}`}>
          <button
            className="runtime-heading"
            onClick={() => setValuesOpen(!valuesOpen)}
            aria-expanded={valuesOpen}
            title={valuesOpen ? "Свернуть значения кадра" : "Показать значения кадра"}
          >
            <ChevronRight className="runtime-chevron" size={13} />
            <Gauge size={13} /><span>Значения кадра</span>
            {props.frame && <small>#{props.frame.seq}</small>}
          </button>
          {valuesOpen && (
            <div className="runtime-values">
              {dynamic ? Object.entries(dynamic).map(([name, value]) => (
                <div className="runtime-value" key={name}><span>{name}</span><b>{formatValue(value)}</b></div>
              )) : tab === "globals" ? Object.entries(props.frame?.globals || {}).map(([name, value]) => (
                <div className="runtime-value" key={name}><span>{name}</span><b>{formatValue(value)}</b></div>
              )) : <span className="muted">Нет данных кадра</span>}
            </div>
          )}
        </div>
      </>}
    </aside></ParameterSources.Provider>
  );
}

function formatValue(value: number) {
  if (Math.abs(value) >= 1000) return value.toFixed(0);
  if (Math.abs(value) >= 10) return value.toFixed(2);
  return value.toFixed(3);
}
