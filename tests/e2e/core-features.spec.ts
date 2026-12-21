import { test, expect } from "@playwright/test";
import { needsCore, needsReason, needsReport, BASE_FUNCTIONS, CORE_FEATURES } from "../../src/engine/coreFeatures";
import { coreVerdict, VERSION } from "../../src/version";
import { normalizePreset } from "../../src/engine/preset";
import { stampPreset } from "../../src/engine/presetFile";
import { DEFAULT_BASE, type ObjectKind, type RigObject, type RigPreset } from "../../src/types";

/*
 * Требование сцены к ядру (`needs`) — не «чем записан файл», а «что нужно,
 * чтобы посчиталось». Проверяется по содержимому: виды объектов, функции и
 * параметры, которые реально используются, и то, чего в языке уже нет.
 */

function preset(objects: Partial<RigObject>[], globals = ""): RigPreset {
  const scene = objects.map((object, index) => ({
    id: `o${index}`, name: `Объект ${index}`, kind: "sprite" as ObjectKind, enabled: true,
    image: null, parentId: null, pivot: { x: 0.5, y: 0.5 }, base: { ...DEFAULT_BASE },
    script: "", width: 100, height: 100, ...object,
  }));
  return {
    version: 3, name: "Сцена", canvas: { width: 1000, height: 600 },
    objects: scene, globals,
    runtime: { fpsMode: "limited", fpsLimit: 60 },
    overlay: {}, modules: [],
  } as unknown as RigPreset;
}

test("требование: простая сцена просит минимум", () => {
  const simple = preset([{ script: "x = smooth(mic.loudness * 10, 80)\ny = spring(0, 2, 0.4)" }]);
  expect(needsCore(simple)).toBe(1);

  // Требование растёт только вслед за содержимым, а не вслед за редактором.
  expect(needsCore(preset([{ kind: "shape" }]))).toBe(20);
  expect(needsCore(preset([{ kind: "light" }]))).toBe(21);
  expect(needsCore(preset([], "x = count(mic.talking.up)"))).toBe(16);
  expect(needsCore(preset([{ script: "y = near(x, 1, 0.1) * 5" }]))).toBe(9);
  expect(needsCore(preset([{ mask: { src: null } } as Partial<RigObject>]))).toBe(19);
  expect(needsCore(preset([{ warp: {} } as Partial<RigObject>]))).toBe(1); // retired geometry is not a feature
});

test("требование: своя переменная — только имя слева, которого язык не знает", () => {
  // Параметр, канал и их синонимы заняты языком: это не объявление.
  expect(needsCore(preset([{ script: "rot = 5\nsize_x = 1\nx_behaviour = 0" }]))).toBeLessThan(25);

  // Переменная события живёт в блоке: `a = a + 1` поколения не поднимает.
  const inEvent = preset([{ script: "x = 1\non start {\n  a = a + 1\n}" }]);
  expect(needsCore(inEvent)).toBeLessThan(25);

  // Глобальный скрипт: незнакомое имя слева — глобальная переменная, а не своя.
  expect(needsCore(preset([{ script: "x = 1" }], "face_seen = 1"))).toBeLessThan(25);

  // А в объекте такое же имя — уже своя переменная.
  expect(needsCore(preset([{ script: "face_seen = 1\nx = face_seen" }]))).toBe(25);
});

test("требование: строки и комментарии не считаются кодом", () => {
  // Сообщение с вызовом внутри — это текст, а не формула.
  const message = preset([{
    script: 'text = "count(mic.talking.up) функций нет"\n// тут был count(mic.x.up)\nx = 1',
  }]);
  expect(needsCore(message)).toBeLessThan(16);

  // Присваивание строки само по себе — уже новое поколение языка.
  expect(needsCore(preset([{ script: 'text = "привет"' }]))).toBe(12);
});

test("требование: незнакомый вызов не притворяется старым", () => {
  const report = needsReport(preset([{ script: "x = mystery(1, 2)" }]));
  expect(report.unknown).toEqual(["mystery"]);
  expect(report.needs).toBe(VERSION.core);
  // Вердикт предупреждает, только если ядро уже ломало язык.
  expect(coreVerdict({ core: VERSION.core, acceptsFrom: 1 }, report).note).toBeNull();
  expect(coreVerdict({ core: VERSION.core, acceptsFrom: 16 }, report).state).toBe("incompatible");
});

test("требование: убранное из языка видно по сцене", () => {
  const report = needsReport(preset([{
    script: "x = 1",
    // hold остался в старых сценах: поколение сцены маленькое, а ядро его уже не разбирает.
  }], "x = 1"));
  expect(report.removed).toEqual([]);

  const old = needsReport(preset([{ script: "on mic.talking.hold(0.2) { x = 1 }" }]));
  expect(old.removed.map((item) => item.removed)).toEqual([16]);
  expect(old.needs).toBeLessThan(16);
});

test("требование: таблица признаков согласована с поколениями", () => {
  // Каждый признак ссылается на существующее поколение, а убранные — позже
  // своего появления: иначе таблица начнёт врать.
  for (const feature of CORE_FEATURES) {
    expect(feature.since).toBeGreaterThanOrEqual(1);
    expect(feature.since).toBeLessThanOrEqual(VERSION.core);
    if (feature.removed) expect(feature.removed).toBeGreaterThan(feature.since);
  }
  // Базовые функции не дублируются в признаках: иначе одно имя жило бы дважды.
  const inFeatures = new Set(CORE_FEATURES.flatMap((feature) => feature.functions ?? []));
  for (const name of BASE_FUNCTIONS) expect(inFeatures.has(name)).toBe(false);
});

test("требование: у числа есть причина, и она называется", () => {
  // Пустая сцена: только базовые формулы.
  expect(needsReason(needsReport(preset([{ script: "x = 1" }])))).toBe("только базовые формулы");

  // Причина — признаки, давшие максимум: рядом с числом человек видит, что
  // именно держит сцену на этом поколении, а не гадает.
  const mask = needsReport(preset([{ script: "x = 1", mask: { enabled: true } }]));
  expect(mask.needs).toBe(19);
  expect(needsReason(mask)).toContain("маска");

  const light = needsReport(preset([{ kind: "light" }]));
  expect(light.needs).toBe(21);
  expect(needsReason(light)).toContain("свет");

  // Материал поднимает требование до своего поколения, и причина называет его.
  const material = needsReport(preset([{ kind: "sprite", material: { roughness: { value: 0.3 } } } as Partial<RigObject>]));
  expect(material.needs).toBe(22);
  expect(needsReason(material)).toContain("материал");

  // Отражение из скрипта — 23.
  const ior = needsReport(preset([{ kind: "sprite", script: "ior = 1.4" } as Partial<RigObject>]));
  expect(ior.needs).toBe(23);
  expect(needsReason(ior)).toContain("отражение");

  // Поведение-добавка — 24: старое ядро не знает канала и вернуло бы ноль.
  const channel = preset([{ kind: "sprite", script: "x = inherit + x_behaviour" } as Partial<RigObject>]);
  expect(needsReport(channel).needs).toBe(24);
  expect(needsReason(needsReport(channel))).toContain("поведение");

  // Своя переменная объекта — 25: без неё ядро ответило бы «неизвестное имя».
  const local = preset([{ script: "eye_target = 1\nx = eye_target" }]);
  expect(needsReport(local).needs).toBe(25);
  expect(needsReason(needsReport(local))).toContain("своя переменная");

  // Незнакомый вызов важнее подписей: он и есть причина текущего поколения.
  expect(needsReason(needsReport(preset([{ script: "x = mystery(1)" }])))).toContain("mystery()");
});

test("требование: файл уносит его с собой", () => {
  // Самая новая механика **скрипта** — своя переменная объекта: она держит
  // сцену на 25. `vars` в кадре (ядро 26) — контракт редактора, а не формул:
  // такой скрипт посчитается и на 25, поэтому требование сцены не растёт.
  const scene = preset([{
    kind: "sprite",
    script: "eye_target = 1\nsizeX = inherit * sizeX_behaviour\nx = eye_target",
  } as Partial<RigObject>]);
  const stamped = stampPreset(scene);
  expect(stamped.built).toContain(VERSION.core.toString());
  expect(stamped.needs).toBe(25);

  // Требование переживает чтение файла, чтобы более старое ядро его увидело.
  const read = normalizePreset(stamped)!;
  expect(read.needs).toBe(25);
  // В памяти сцены требования нет: оно считается при записи.
  expect(scene.needs).toBeUndefined();
});

test("единый артмеш требует watch ядро 27, формат 8 читается и сохраняется текущим",async()=>{
 const {generateRegularArt}=await import("../../src/engine/artDeformation");
 const {PRESET_FORMAT}=await import("../../src/version");
 const scene=preset([{artMesh:generateRegularArt(2,2,100,100),artPose:{v0:{x:3,y:4}}}]);
 const stamped=stampPreset(scene);
 expect(stamped.version).toBe(PRESET_FORMAT);expect(stamped.needs).toBe(27);
 expect(normalizePreset({...stamped,version:8})!.objects[0].artMesh).toEqual(scene.objects[0].artMesh);
 expect(needsReport(scene).reasons.some(r=>r.since===27)).toBe(true);
 expect(coreVerdict({core:26,acceptsFrom:16},{needs:stamped.needs!}).state).toBe("older");
 expect(normalizePreset(stamped)!.objects[0].artMesh).toEqual(scene.objects[0].artMesh);
 expect(needsCore(preset([{script:"states_art_w0_0 = .5"}]))).toBe(27);
 expect(needsCore(preset([{script:"x = 0"}]))).toBe(1);
});

test("retired warp output formulas are diagnosed instead of silently acting as deformation",()=>{
 const report=needsReport(preset([{script:"warpTLx = 10"}]));
 expect(report.removed).toContainEqual({label:"деформация (`warp…`)",removed:28});
 expect(coreVerdict({core:28,acceptsFrom:28},report).state).toBe("incompatible");
});
