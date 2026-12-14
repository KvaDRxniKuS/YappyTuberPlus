import { expect, test } from "@playwright/test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/*
 * Раскладка «сцена + инспектор».
 *
 * Правило, которое здесь закреплено: **инспектор не отнимает у сцены место**.
 * Он живёт вкладкой в правой панели, а центр занят только превью — раньше
 * нижняя половина центра уходила под параметры объекта.
 *
 * Тест читает исходники и стили: браузерных прогонов в песочнице нет, а
 * проверять надо именно раскладку, а не поведение компонентов. Если кто-то
 * вернёт инспектор под сцену, тест это заметит сразу, а не на глаз через
 * неделю.
 */

const root = process.cwd();
const read = (path: string) => readFileSync(join(root, path), "utf8");

/** Фрагмент между двумя маркерами: так проверяется «что внутри main». */
function between(text: string, start: string, end: string): string {
  const from = text.indexOf(start);
  const to = text.indexOf(end, from + start.length);
  expect(from, `маркер «${start}» найден`).toBeGreaterThan(-1);
  expect(to, `маркер «${end}» найден`).toBeGreaterThan(from);
  return text.slice(from, to);
}

test("inspector and scene are independent dock panels", () => {
  const app=read("src/App.tsx"),dock=read("src/components/DockWorkspace.tsx");
  expect(app).toContain("<DockWorkspace");expect(app).toContain("inspector={(");
  expect(dock).toContain('role="tab"');expect(dock).toContain('role="separator"');
  expect(app).not.toContain('className="right-workspace"');
});
test("default workspace contains every panel once with parameters following states", () => {
  const source=read("src/engine/workspace.ts");
  expect(source).toContain("['behaviour','states','parameters','shape','inputs','modules','object','globals']");
});

test("сцена занимает центр целиком, поле sceneHeight больше не используется", () => {
  const css = read("src/styles.css");
  expect(css).toContain(".center-workspace { min-width: 0; min-height: 0; display: flex;");
  expect(css).toContain(".center-workspace > .scene-panel { flex: 1 1 auto; }");
  expect(css).toContain(".inspector-slot > .inspector { flex: 1 1 auto; }");

  const app = read("src/App.tsx");
  // Клэмп и сплиттер высоты убраны: сцена не делится ни с кем.
  expect(app).not.toContain("limits.sceneHeight");
  expect(app).not.toContain('resize("sceneHeight"');
  expect(app).not.toContain("splitter-horizontal");
});

test("предупреждения кадра — своя свёрнутая секция рядом со значениями", () => {
  // Раньше диагностика висела под значениями кадра и не сворачивалась: пять
  // сообщений от одной формулы отнимали у скрипта треть колонки навсегда.
  const panel = read("src/components/RightPanel.tsx");
  const css = read("src/styles.css");

  // Своя секция со своим состоянием и заголовком: число видно и в свёрнутом виде.
  expect(panel).toContain("warningsOpen");
  expect(panel).toContain("Предупреждения</span>");
  expect(panel).toContain("<small>{warningCount}</small>");
  // Порядок: сначала предупреждения, потом значения — сообщения не внутри значений.
  const warnings = panel.indexOf("warnings-panel");
  const messages = panel.indexOf("className=\"runtime-diagnostics\"");
  const values = panel.indexOf("<span>Значения кадра</span>");
  expect(warnings).toBeGreaterThan(-1);
  expect(messages).toBeGreaterThan(warnings);
  expect(values).toBeGreaterThan(messages);

  // Раскрывается сам на новое сообщение, а не на каждый кадр с той же ошибкой.
  expect(panel).toContain("const warningKey =");
  expect(panel).toContain("}, [warningKey]);");
  // Нет сообщений — нет и пустой полосы.
  expect(panel).toContain("{warningCount > 0 && (");

  // Заголовок отличается от «Значений кадра», и секция ниже по высоте.
  expect(css).toContain(".warnings-panel .runtime-heading {");
  expect(css).toContain(".runtime-panel.open.warnings-panel { max-height: 32%; }");
});

test("плашки-переключатели не растягиваются на всю панель", () => {
  // Отдельная строка — плашка по размеру кнопок. `.dense` остаётся только там,
  // где она стоит рядом с подписью в `.behaviour-state` (направление доворота).
  const light = read("src/components/LightSection.tsx");
  const overlay = light.slice(light.indexOf('<div className="segmented'));
  expect(light).toContain('className="segmented small inline" title="Обычное наложение');
  expect(overlay).toContain("inline");

  const behaviour = read("src/components/BehaviourPanel.tsx");
  expect(behaviour).toContain('className="segmented small inline" title="Форма волны мерцания"');
  const presetRule = between(behaviour, '<div className="preset-rule"', "preset-rule-head");
  expect(presetRule.length).toBeGreaterThan(0);
  expect(behaviour).toContain(`className="segmented small inline">
              <button
                className={rule.mode === "only" ? "active" : ""}`);
});
