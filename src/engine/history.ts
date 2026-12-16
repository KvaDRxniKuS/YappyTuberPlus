import {retainedDataBytes} from "./retainedSize";
import type { RigPreset } from "../types";
import { assetIdOf } from "./assets";

/**
 * История изменений пресета вместе с выделением.
 *
 * Хранит снимки целиком (пресет неизменяемый, поэтому снимок — это просто
 * ссылка). Одинаковые быстрые правки одного поля склеиваются по ключу
 * `coalesce`, чтобы набор имени не создавал шаг на каждую букву.
 */
export interface HistorySnapshot {
  preset: RigPreset;
  selection: string[];
  /** Identifies a project across undo/redo; absent in older callers. */
  projectId?: string;
}

interface Step {
  snapshot: HistorySnapshot;
  label: string;
  key?: string;
  at: number;
}

export class History {
  private past: Step[] = [];
  private future: Step[] = [];

  constructor(private readonly limit = 100, private readonly coalesceMs = 700, private readonly byteLimit = 64*1024*1024) {}

  get canUndo(): boolean { return this.past.length > 0; }
  get canRedo(): boolean { return this.future.length > 0; }
  get undoLabel(): string | null { return this.past.at(-1)?.label ?? null; }
  get redoLabel(): string | null { return this.future.at(-1)?.label ?? null; }
  get depth(): number { return this.past.length; }

  /** Запоминает состояние **до** изменения. Повторный вызов с тем же ключом склеивается. */
  record(snapshot: HistorySnapshot, label: string, key?: string, now = Date.now()): void {
    this.future = [];
    const last = this.past.at(-1);
    if (key && last && last.key === key && now - last.at < this.coalesceMs) {
      last.at = now;
      return;
    }
    this.past.push({ snapshot, label, key, at: now });
    if (this.past.length > this.limit) this.past.shift();
    this.trim();
  }

  undo(current: HistorySnapshot, now = Date.now()): HistorySnapshot | null {
    const step = this.past.pop();
    if (!step) return null;
    this.future.push({ snapshot: current, label: step.label, at: now });
    this.trim();
    return step.snapshot;
  }

  redo(current: HistorySnapshot, now = Date.now()): HistorySnapshot | null {
    const step = this.future.pop();
    if (!step) return null;
    this.past.push({ snapshot: current, label: step.label, at: now });
    this.trim();
    return step.snapshot;
  }

  private trim(): void {
    // Count shared subtrees once, including redo; never allocate JSON copies.
    while(this.past.length+this.future.length>1&&retainedDataBytes([...this.past,...this.future].map(s=>s.snapshot),this.byteLimit)>this.byteLimit){
      if(this.past.length)this.past.shift();else this.future.shift();
    }
  }

  /**
   * Файлы, на которые ссылаются снимки истории.
   *
   * Уборка хранилища (панель «Файлы объектов») обязана их сохранить: иначе
   * Ctrl+Z вернёт объект, а его картинка уже удалена. На старте история пуста,
   * поэтому автоматическая уборка видит только открытый пресет.
   */
  assetIds(): Set<string> {
    const ids = new Set<string>();
    for (const step of [...this.past, ...this.future]) {
      for (const object of step.snapshot.preset.objects) {
        const image = assetIdOf(object.image);
        if (image) ids.add(image);
        const media = assetIdOf(object.media?.src);
        if (media) ids.add(media);
      }
    }
    return ids;
  }

  clear(): void {
    this.past = [];
    this.future = [];
  }
}

/** Chat history is not a rig undo step. Preserve it only within the same
 * project; undoing a project open must restore that project's own data. */
export function assistantSafeHistoryPreset(snapshot:HistorySnapshot,current:RigPreset,currentProjectId:string):RigPreset{
 if(!snapshot.projectId||snapshot.projectId!==currentProjectId)return snapshot.preset;
 const next={...snapshot.preset};
 if(Object.hasOwn(current,'assistant'))next.assistant=current.assistant;else delete next.assistant;
 return next;
}
