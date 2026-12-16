import type { ExternalSourceConfig, ExternalSourceRule, ExternalTextConfig, ModuleInstance, TrackerCalibration } from "../types";
import type { ModuleInputSpec } from "./registry";
import { TRACKER_INFO, TRACKER_TRANSPORTS, calibratablePath } from "./tracker";

/**
 * Внешний источник: значения приходят из сети и превращаются во входы модуля.
 *
 * Модуль `external` — «быстрый путь» создания интеграции: адрес, транспорт и
 * таблица отображения живут в настройках экземпляра (то есть в пресете), код не
 * нужен. Детальная настройка — у каждого входа: подпись, границы и длительность
 * значения. Число из источника не пересчитывается: шкалу меняет скрипт.
 *
 * `ws` (WebSocket) работает в окне и не подчиняется CORS, поэтому одинаково
 * живёт в браузере и в приложении. `http`, `sse` и `osc` поднимает Rust
 * (`src-tauri/src/sources.rs`): браузерные запросы упёрлись бы в CORS, а до UDP
 * из вебвью не добраться вовсе. В браузере эти транспорты честно пишут, что
 * доступны только в приложении.
 */

/**
 * Все транспорты, которые понимает движок источников.
 *
 * Трекеры лица стоят здесь наравне с остальными: у них та же таблица
 * отображения и тот же приём значений, отличается только приёмник. В общем
 * списке «Внешнего источника» их нет — для них есть отдельные модули со своим
 * редактором (`GENERIC_TRANSPORTS`).
 */
export const EXTERNAL_TRANSPORTS: ExternalSourceConfig["transport"][] = [
  "ws", "http", "sse", "osc", "twitch", ...TRACKER_TRANSPORTS,
];

/** Транспорты общего модуля «Внешний источник»: трекеры настраиваются отдельно. */
export const GENERIC_TRANSPORTS: ExternalSourceConfig["transport"][] = ["ws", "http", "sse", "osc", "twitch"];

/** Подсказка адреса и поведение транспорта: одна таблица для панели и проверок. */
export const TRANSPORT_INFO: Record<ExternalSourceConfig["transport"], {
  label: string;
  placeholder: string;
  /** Транспорт выполняет Rust, а не окно. */
  native: boolean;
}> = {
  ws: { label: "WebSocket", placeholder: "ws://127.0.0.1:17801/inputs", native: false },
  http: { label: "HTTP-опрос", placeholder: "http://127.0.0.1:17802/state", native: true },
  sse: { label: "SSE-поток", placeholder: "http://127.0.0.1:17802/events", native: true },
  osc: { label: "OSC (UDP)", placeholder: "udp://0.0.0.0:9000", native: true },
  // Twitch — не адрес, а сервис: поля у него свои (Client ID, канал, события).
  twitch: { label: "Twitch", placeholder: "", native: true },
  // Трекеры: адрес — это телефон, а не сервер. Подсказка показывает IP.
  ifacialmocap: { label: TRACKER_INFO.ifacialmocap.label, placeholder: "192.168.1.7", native: true },
  vtuberstudio: { label: TRACKER_INFO.vtuberstudio.label, placeholder: "192.168.1.7", native: true },
  facemotion3d: { label: TRACKER_INFO.facemotion3d.label, placeholder: "192.168.1.7", native: true },
};

/** Транспорт выполняет Rust: у него своя нативная часть и своя пауза опроса. */
export function isNativeTransport(transport: ExternalSourceConfig["transport"]): boolean {
  return transport !== "ws";
}

/** Twitch ходит в свой API: адрес у него не спрашивают, спрашивают канал. */
export function isTwitchTransport(transport: ExternalSourceConfig["transport"]): boolean {
  return transport === "twitch";
}

/** Типы источника живут в `types.ts` вместе с настройками экземпляра. */
export type ExternalRule = ExternalSourceRule;
export type { ExternalSourceConfig };

/** Пустой источник для нового экземпляра. */
export function defaultExternalSource(): ExternalSourceConfig {
  return {
    transport: "ws",
    url: "",
    mapping: [{ input: "value", path: "$.value", min: 0, max: 1 }],
    reconnect: true,
    intervalMs: 1000,
  };
}

function readNumber(value: unknown, fallback: number): number {
  const parsed = typeof value === "number" ? value : Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
}

/**
 * Кириллица в латиницу: имена входов должны быть пригодны для скрипта.
 * Без этого «Смена аватара» превращалась бы в пустое имя и две награды
 * с русскими названиями слились бы в один вход.
 */
const TRANSLIT: Record<string, string> = {
  а: "a", б: "b", в: "v", г: "g", д: "d", е: "e", ё: "e", ж: "zh", з: "z", и: "i",
  й: "y", к: "k", л: "l", м: "m", н: "n", о: "o", п: "p", р: "r", с: "s", т: "t",
  у: "u", ф: "f", х: "h", ц: "c", ч: "ch", ш: "sh", щ: "sch", ъ: "", ы: "y", ь: "",
  э: "e", ю: "yu", я: "ya",
};

function transliterate(text: string): string {
  return text
    .split("")
    .map((char) => {
      const lower = char.toLowerCase();
      const latin = TRANSLIT[lower];
      if (latin === undefined) return char;
      return char === lower ? latin : latin.toUpperCase();
    })
    .join("");
}

/** Пределы истории сообщений: столько строк держим и читаем из скрипта. */
export const TEXT_HISTORY_MIN = 1;
export const TEXT_HISTORY_MAX = 100;
export const TEXT_HISTORY_DEFAULT = 12;
/** Срок хранения сообщения: в секундах, `0` — только по количеству. */
export const TEXT_RETAIN_MIN = 0;
export const TEXT_RETAIN_MAX = 86_400;
export const TEXT_RETAIN_DEFAULT = 300;

/** Настройки текста: путь обязателен, остальное — с понятными умолчаниями. */
function readTextConfig(raw: unknown): ExternalTextConfig | undefined {
  if (!raw || typeof raw !== "object") return undefined;
  const item = raw as Record<string, unknown>;
  const path = String(item.path ?? "").trim();
  if (!path) return undefined;
  const authorPath = String(item.authorPath ?? "").trim();
  const input = String(item.input ?? "").trim();
  const history = Number(item.history);
  const retain = Number(item.retainSeconds);
  return {
    path,
    authorPath: authorPath || undefined,
    // Имя входа нужно скрипту (`twitch.chat.message`), поэтому оно латиницей.
    input: input ? readInputName(input) : undefined,
    history: Number.isFinite(history)
      ? Math.min(TEXT_HISTORY_MAX, Math.max(TEXT_HISTORY_MIN, Math.round(history)))
      : TEXT_HISTORY_DEFAULT,
    // Срок хранения — рядом с количеством: сообщение живёт, пока не истечёт
    // время и пока его не вытеснят новые. Ноль снимает ограничение по времени.
    retainSeconds: Number.isFinite(retain) && item.retainSeconds !== undefined
      ? Math.min(TEXT_RETAIN_MAX, Math.max(TEXT_RETAIN_MIN, Math.round(retain)))
      : TEXT_RETAIN_DEFAULT,
    showAuthor: item.showAuthor !== false,
  };
}

/** Имя входа только латиницей: оно попадает в выражение скрипта. */
export function externalInputName(raw: unknown): string {
  return readInputName(raw);
}

function readInputName(raw: unknown): string {
  const name = transliterate(String(raw ?? ""))
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9_]+/g, "_")
    .replace(/^_+|_+$/g, "");
  return /^[a-z_]/.test(name) ? name.slice(0, 24) : name ? `v_${name}`.slice(0, 24) : "";
}

/** Порт из настроек: целое 1…65535, иначе «не задан» (возьмётся умолчание). */
function readPort(value: unknown): number | undefined {
  if (value === undefined || value === null || value === "") return undefined;
  const parsed = Number(value);
  if (!Number.isFinite(parsed)) return undefined;
  const port = Math.round(parsed);
  return port >= 1 && port <= 65_535 ? port : undefined;
}

/**
 * Эталон позы телефона из пресета.
 *
 * Читаются только калибруемые пути головы и глаз: мимика и служебные поля в
 * эталон не попадают, даже если старый файл их туда записал. Пустой эталон —
 * это «калибровки нет»: ноль вместо неё ничего не изменил бы, но карточка
 * показывала бы кнопку «Сбросить» без причины.
 */
/**
 * Эталон позы из настроек: только голова и глаза и только числа.
 *
 * Читается и из пресета, и из профиля приложения — правило одно, поэтому
 * проверка живёт здесь.
 */
export function readCalibration(value: unknown): TrackerCalibration | undefined {
  if (!value || typeof value !== "object") return undefined;
  const raw = value as Record<string, unknown>;
  const offsets: Record<string, number> = {};
  const rawOffsets = raw.offsets && typeof raw.offsets === "object" ? raw.offsets as Record<string, unknown> : {};
  for (const [key, item] of Object.entries(rawOffsets)) {
    const flat = key.trim().replace(/^\$\.?/, "");
    if (!flat || !calibratablePath(flat)) continue;
    const parsed = typeof item === "number" ? item : Number(item);
    if (!Number.isFinite(parsed)) continue;
    offsets[flat] = parsed;
  }
  if (Object.keys(offsets).length === 0) return undefined;
  const at = Number(raw.at);
  return { at: Number.isFinite(at) && at > 0 ? at : 0, offsets };
}

/** Источник из настроек экземпляра: битые поля заменяются безопасными. */
export function readExternalSource(config: Record<string, unknown> | undefined): ExternalSourceConfig {
  const raw = (config?.source ?? undefined) as Partial<ExternalSourceConfig> | undefined;
  const source = raw && typeof raw === "object" ? raw : {};
  const transport = EXTERNAL_TRANSPORTS.includes(source.transport as ExternalSourceConfig["transport"])
    ? (source.transport as ExternalSourceConfig["transport"])
    : "ws";
  const mapping = (Array.isArray(source.mapping) ? (source.mapping as unknown[]) : [])
    .map((item): ExternalRule | null => {
      if (!item || typeof item !== "object") return null;
      const rule = item as Record<string, unknown>;
      const input = readInputName(rule.input);
      const path = String(rule.path ?? "").trim();
      if (!input || !path) return null;
      const kind = rule.kind === "db" || rule.kind === "flag" ? rule.kind : "level";
      // Условие читается только осмысленное: путь обязателен, сравнение — нет.
      const whenPath = rule.when && typeof rule.when === "object"
        ? String((rule.when as Record<string, unknown>).path ?? "").trim()
        : "";
      const whenRaw = rule.when as Record<string, unknown> | undefined;
      const when = whenPath
        ? {
          path: whenPath,
          equals: typeof whenRaw?.equals === "string" && whenRaw.equals ? whenRaw.equals : undefined,
          contains: typeof whenRaw?.contains === "string" && whenRaw.contains ? whenRaw.contains : undefined,
          ignoreCase: whenRaw?.ignoreCase === true ? true : undefined,
        }
        : undefined;
      return {
        input,
        path,
        label: typeof rule.label === "string" && rule.label.trim() ? rule.label.trim().slice(0, 24) : undefined,
        kind,
        min: rule.min === undefined ? undefined : readNumber(rule.min, 0),
        max: rule.max === undefined ? undefined : readNumber(rule.max, 1),
        step: rule.step === undefined ? undefined : readNumber(rule.step, 0.01),
        holdMs: rule.holdMs === undefined ? 0 : Math.max(0, readNumber(rule.holdMs, 0)),
        rewardMode: rule.rewardMode === "toggle" || rule.rewardMode === "timed-toggle" ? rule.rewardMode : undefined,
        event: typeof rule.event === "string" && rule.event.trim() ? rule.event.trim() : undefined,
        when,
        fallback: rule.fallback === undefined ? undefined : readNumber(rule.fallback, 0),
        count: rule.count === true ? true : undefined,
      };
    })
    .filter((rule): rule is ExternalRule => rule !== null)
    // Один вход — одно правило: иначе значение зависело бы от порядка строк.
    .filter((rule, index, list) => list.findIndex((item) => item.input === rule.input) === index);
  return {
    transport,
    url: typeof source.url === "string" ? source.url.trim() : "",
    subscribe: typeof source.subscribe === "string" && source.subscribe.trim() ? source.subscribe.trim() : undefined,
    mapping,
    reconnect: source.reconnect !== false,
    intervalMs: Math.min(600_000, Math.max(100, readNumber(source.intervalMs, 1000))),
    clientId: typeof source.clientId === "string" && source.clientId.trim() ? source.clientId.trim() : undefined,
    // Трекер: адрес телефона и порты. Пустой адрес — законное состояние,
    // поэтому он не превращается в undefined: панель правит поле как есть.
    host: typeof source.host === "string" ? source.host.trim() : "",
    port: readPort(source.port),
    listenPort: readPort(source.listenPort),
    trackerStaleMs: Math.min(600_000, Math.max(0, readNumber(source.trackerStaleMs, 3000))),
    text: readTextConfig(source.text),
    channel: typeof source.channel === "string" && source.channel.trim()
      ? source.channel.trim().toLowerCase().replace(/^@/, "")
      : undefined,
    // Эталон трекера: путь — плоский ключ кадра (`head.rx`), как в живой таблице.
    calibration: readCalibration(source.calibration),
  };
}

/**
 * Входы экземпляра берутся из таблицы отображения: добавили строку — появился
 * вход. Шаблон `inputs` работает запасным вариантом, пока таблица пуста, чтобы
 * новый модуль не был «без входов».
 */
export function externalInputs(module: ModuleInstance, fallback: ModuleInputSpec[] = []): ModuleInputSpec[] {
  const source = readExternalSource(module.config as Record<string, unknown>);
  if (source.mapping.length === 0) return fallback;
  return source.mapping.map((rule) => ({
    name: rule.input,
    label: rule.label || rule.input,
    min: rule.kind === "db" ? (rule.min ?? -80) : (rule.min ?? 0),
    max: rule.kind === "db" ? (rule.max ?? 0) : (rule.max ?? 1),
    // Шаг берётся из строки таблицы: у счётчиков сообщений и bits он целый,
    // у громкости — сотые. Паспорт входа читает его как `<вход>.step`.
    step: rule.step ?? (rule.kind === "flag" ? 1 : 0.01),
    kind: rule.kind ?? "level",
    hint: `${rule.path}${rule.holdMs ? ` · длительность ${Math.round(rule.holdMs)} мс` : ""}`,
  }));
}

/**
 * Значение по пути `$.data.bpm` / `$.items[0].n`.
 *
 * Поддержаны объекты, массивы и индексы — этого хватает и для Twitch EventSub
 * (`$.event.total`), и для простых мостов (`$.hr`). Строки не превращаются в
 * числа: «да» вместо 1 — это ошибка конфигурации, а не значение.
 */
export function readPath(payload: unknown, path: string): unknown {
  let rest = path.trim();
  if (rest === "$" || rest === "") return payload;
  if (rest.startsWith("$")) rest = rest.slice(1);
  let current: unknown = payload;
  let index = 0;
  while (index < rest.length) {
    const char = rest[index];
    if (char === ".") { index += 1; continue; }
    if (char === "[") {
      const close = rest.indexOf("]", index);
      if (close === -1) return undefined;
      // Ключ может быть в кавычках: у OSC адрес содержит слэши —
      // `$["/avatar/parameters/HR"]`, иначе путь не разобрать.
      let key = rest.slice(index + 1, close).trim();
      if (key.length >= 2 && (key[0] === '"' || key[0] === "'") && key[key.length - 1] === key[0]) {
        key = key.slice(1, -1);
      }
      current = step(current, key);
      index = close + 1;
      continue;
    }
    let end = index;
    while (end < rest.length && rest[end] !== "." && rest[end] !== "[") end += 1;
    current = step(current, rest.slice(index, end));
    index = end;
  }
  return current;
}

function step(value: unknown, key: string): unknown {
  if (value === null || value === undefined) return undefined;
  if (Array.isArray(value)) {
    const position = Number(key);
    return Number.isInteger(position) ? value[position] : undefined;
  }
  if (typeof value === "object") return (value as Record<string, unknown>)[key];
  return undefined;
}

/** Число из значения JSON: логическое — 0/1, строка-число — число. */
export function toNumber(value: unknown): number | null {
  if (typeof value === "number") return Number.isFinite(value) ? value : null;
  if (typeof value === "boolean") return value ? 1 : 0;
  if (typeof value === "string" && value.trim() !== "") {
    const parsed = Number(value);
    return Number.isFinite(parsed) ? parsed : null;
  }
  return null;
}

/**
 * Подходит ли правило к этому сообщению.
 *
 * Условие нужно, когда одно сообщение описывает разные события: у награды есть
 * `reward.cost`, у рейда — `viewers`. `when` позволяет не смешивать их в одну
 * строку и не читать «пустое» поле как ноль.
 */
export function ruleMatches(rule: ExternalRule, payload: unknown): boolean {
  if (!rule.when) return true;
  const raw = readPath(payload, rule.when.path);
  const source = raw === undefined || raw === null ? "" : String(raw);
  // Команды чата люди пишут как угодно: «!Dance» и «!dance» — одно и то же.
  const fold = (text: string) => (rule.when?.ignoreCase ? text.toLowerCase() : text);
  const text = fold(source);
  if (rule.when.equals !== undefined) return text === fold(rule.when.equals);
  if (rule.when.contains !== undefined) return text.includes(fold(rule.when.contains));
  return text !== "";
}

/**
 * Применение правила к значению: границы.
 *
 * Никаких множителей: источник отдаёт число в своих единицах (баллы, bits,
 * удары в минуту), и вход принимает его как есть. Привести к другой шкале —
 * дело скрипта (`twitch.cheer / 100`), который и так пишет пользователь.
 */
export function applyRule(rule: ExternalRule, raw: unknown): number | null {
  // Поля нет или оно не число (у фоллова приходит дата) — берём `fallback`:
  // «событие пришло» само по себе значение.
  const source = toNumber(raw) === null && rule.fallback !== undefined ? rule.fallback : raw;
  const value = toNumber(source);
  if (value === null) return null;
  let result = value;
  if (rule.min !== undefined) result = Math.max(rule.min, result);
  if (rule.max !== undefined) result = Math.min(rule.max, result);
  return result;
}

/** Все входы из одного сообщения: `{ hr: 72, cheer: 100 }`. */
/**
 * Пакет → входы.
 *
 * `offsets` — эталон позы телефона: он вычитается из значения **до** границ
 * правила. Порядок важен: телефон, у которого нейтраль на 20°, не должен
 * упираться в предел −90…90 из-за собственного наклона.
 */
export function applyMapping(
  payload: unknown,
  mapping: ExternalRule[],
  offsets?: Record<string, number>,
): Record<string, number> {
  const values: Record<string, number> = {};
  for (const rule of mapping) {
    // Счётчик считает хост: тут значение из поля только мешало бы.
    if (rule.count) continue;
    if (!ruleMatches(rule, payload)) continue;
    const value = applyRule(rule, calibrated(rule.path, readPath(payload, rule.path), offsets));
    if (value !== null) values[rule.input] = value;
  }
  return values;
}

/**
 * Значение поля с вычтенным эталоном; строки и флаги не трогаются.
 *
 * Калибруется только поза (голова и глаза): мимика ARKit остаётся как есть,
 * даже если эталон пришёл с испорченными путями.
 */
function calibrated(path: string, raw: unknown, offsets: Record<string, number> | undefined): unknown {
  if (!offsets || typeof raw !== "number" || !Number.isFinite(raw)) return raw;
  const key = path.trim().replace(/^\$\./, "");
  if (!calibratablePath(key)) return raw;
  const offset = offsets[key];
  return offset === undefined ? raw : raw - offset;
}

/** Путь по умолчанию для новой строки отображения. */
export function defaultRule(input = "value", path = "$.value"): ExternalRule {
  return { input, path, kind: "level", min: 0, max: 1, holdMs: 0 };
}
