import type { ModuleInstance } from "../types";
import { moduleInputs } from "../modules/values";
import { hasModule, moduleDefinition } from "../modules/registry";
import { localNames } from "./rename";

/**
 * Список того, что можно привязать к слою состояний.
 *
 * Один список на поле параметра и на диалог замены: разъехавшись, они
 * предлагали бы разное. Порядок — от общего к частному (входы модулей,
 * глобальные переменные, свои переменные объекта), имя встречается один раз.
 *
 * Свои переменные читаются из скрипта объекта: локальная переменная живёт
 * только в нём, поэтому список у каждого объекта свой.
 */

export interface ParamItem {
  name: string;
  /** Подпись входа из паспорта: «рот открыт», «угол головы». */
  note?: string;
}

export interface ParamGroup {
  category?: "modules"|"locals"|"globals";
  title: string;
  items: ParamItem[];
}

export interface ParamSources {
  modules: ModuleInstance[];
  /** Имена глобальных переменных: разобранный глобальный скрипт. */
  globals?: string[];
  /** Значения кадра от ядра: `signal.*`, каналы часов и прочее. */
  values?: Record<string, number>;
  /** Переменные, которые ядро отдало в кадре (`frame.globals`). */
  frameGlobals?: Record<string, number>;
  /** Скрипт объекта: из него берутся свои переменные. */
  script?: string;
}

export function paramGroups(sources: ParamSources): ParamGroup[] {
  const seen = new Set<string>();
  const take = (name: string, note?: string): ParamItem | null => {
    if (!name || seen.has(name)) return null;
    seen.add(name);
    return { name, note };
  };
  const items = (list: Array<ParamItem | null>) => (
    list.filter((item): item is ParamItem => item !== null)
  );

  // Вход `value` ручного источника — такой же вход, как остальные: к нему
  // привязывают слой, и ползунок в окне состояний двигает то же значение.
  // Дубля не будет: `take` помнит уже взятые имена, поэтому в «значениях
  // кадра» он второй раз не появится.
  const inputs = items(sources.modules.flatMap((instance) => (
    moduleInputs(instance).map((input) => take(input.key, input.spec.label))
  )));
  const globals = items([
    ...Object.keys(sources.frameGlobals ?? {}).map((name) => take(name)),
    ...(sources.globals ?? []).map((name) => take(name)),
  ]);
  const local = items(localNames(sources.script ?? "").map((name) => take(name)));
  // Всё, что ядро уже знает, но модули не объявили: `signal.*`, каналы часов.
  const rest = items(Object.keys(sources.values ?? {}).map((name) => take(name)));

  const groups: ParamGroup[] = [
    { title: "входы", category: "modules", items: inputs },
    { title: "глобальные", category: "globals", items: globals },
    { title: "свои переменные", category: "locals", items: local },
    { title: "значения кадра", category: "modules", items: rest },
  ];
  return groups.filter((group) => group.items.length > 0);
}
