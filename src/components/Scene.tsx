import {PressureTester} from './PressureTester';
import {ArtMeshDropdown} from './ArtMeshDropdown';
import {toolForCode,toolKey} from '../engine/shortcuts';
import {usePanelUi,usePanelState} from '../workspace/panelUi';
import {artPointBounds,pointHandles,hitPointFrame,transformArtPoint,type PointBounds,type PointHandle} from "../engine/artPointTransform";
import {resolveObjectData} from "../engine/objectData";
import {PressureCurveEditor} from "./PressureCurveEditor";
import {defaultPressureCurve,pressureResponse,type PressureCurve,brushPressure,pressureTravel,pressureBrushValues} from "../engine/brushPressure";
import {worldZone,hitTransform,transformGesture,transformHandles,type TransformHandle} from "../engine/transformTool";
import {SceneToolOptions} from "./SceneToolOptions";
import {rebuildArtTriangles} from "../engine/artMeshQuality";
import {ArtMeshToolsPanel} from "./ArtMeshToolsPanel";
import {disabledIds} from "../engine/frame";
import {ArtMeshPasteDialog} from "./ArtMeshPasteDialog";
import {holdArtSelection,artClipCenter,holdArtMesh,heldArtMesh,type ArtMeshClip,type ArtMeshPasteScale} from "../engine/artMeshClipboard";
import {captureArtAlpha} from "../render/artMeshAlphaSource";
import type {ArtMeshReplacement} from "../engine/artMeshBatch";
import {addArtFace} from "../engine/artMeshFaces";
import {editArtTopology,type ArtTopologyCommand} from "../engine/artMeshTopology";
import {selectArtRegion,type ArtSelectionPoint} from "../engine/artMeshSelection";
import {artSymmetryPairs,mirrorArtDeltas,reflectArtVector} from "../engine/artMeshSymmetry";
import { artFramePoints, artStateOffsets } from "../engine/artMeshPlayback";
import {addArtOffsets} from "../engine/artMeshRuntime";
import {ArtMeshGenerator} from "./ArtMeshGenerator";
import {artEditorPoint,editArtVertices,artBrushWeight,drawArtEditor,inverseArtEditorPoint} from "../render/artMeshEditor";
import {bindArtPoint,artPosition,type ArtDeformation,type ArtOffsets} from "../engine/artDeformation";
import {enterRenderStage} from "../engine/renderProfile";
import { ShortcutGuide } from "./ShortcutGuide";
import { createParentMeshTransforms } from "../render/bend";
import { useEffect, useRef, useState, type RefObject } from "react";
import { BoxSelect, Brush, CircleDot, Crosshair, Focus, Frame, Ghost, Grid3X3, Hand, LassoSelect, LocateFixed, MousePointer2, Move3D, PenTool, Scan, FlipHorizontal2, SlidersHorizontal, ZoomIn, ZoomOut } from "lucide-react";
import type { BasePose, GuideMode, RigFrame, RigObject, RigPreset, Vec2 } from "../types";
import { GUIDE_LABEL } from "../types";
import { groupBounds, objectOutline } from "../render/bounds";
import { createCollector, disposeLighting, resetCollector, retainLightingSources } from "../render/lighting";
import { applyColors, type ColorField, type Rgba } from "../render/color";
import { sceneSampler } from "../render/sceneSample";
import {
  drawRig, prepareRigMeshes, invertAffine, objectMatrix, orderedObjects, scriptHidden, SpriteAssets, staticValues,
  transformPoint, type Affine,
} from "../render/rigCanvas";
import { MediaAssets, MaskMedia } from "../render/media";
import { previewFrame } from "../engine/structure";
import type { StatePreview } from "../engine/states";
import { onAssetsChanged } from "../engine/assets";
import type { TextChannel } from "../render/text";
import {
  boxFromCorners, boxFromPoints, boxIntersects, pointInPolygon, polygonIntersectsBox, selectionRoots,
  subtreeIds, type Box, type Point,
} from "../engine/selection";
import { formatCanvasSize, parseCanvasSize, sameCanvasSize } from "../engine/canvasSize";
import { createOnDemandLoop, onFrameProduced } from "../engine/frameSignal";
import { sameVisualFrame } from "../render/frameChanges";
import { countDraw, countSceneWake } from "../engine/meter";

import { penAction, shapeContentBounds, smoothingOf, traceItem } from "../render/shape";
import { meshSurfaceGeometry } from "../render/mesh";


export type SceneTool =
  | "move" | "pivot" | "pan" | "marquee" | "lasso" | "brush" | "transform"
  /** Деформация существующих вершин артмеша. */
  | "warp"
  /** Базовая геометрия и топология того же артмеша. */
  | "deform"
  /** Перо: точки контура фигуры. */
  | "pen";

export type SelectMode = "replace" | "toggle" | "add";

interface SceneProps {
  projectGeneration?:number;
  preset: RigPreset;
  frameRef: RefObject<RigFrame | null>;
  selectedIds: string[];
  primaryId: string | null;
  tool: SceneTool;
  artSelectionTool?:"move"|"marquee"|"lasso"|"brush";
  showGrid: boolean;
  /** Пауза или стоп: скрытое по входам рисуется полупрозрачным призраком. */
  ghosts: boolean;
  /**
   * Настройка «скрытые призраками» — привычка редактора, а не свойство сцены.
   *
   * Рисуются призраки всё равно только в паузе и стопе (`ghosts`), но галка
   * помнит выбор человека: включил один раз — и в следующей паузе картинка
   * показывает скрытое, а не притворяется кадром.
   */
  ghostPref: boolean;
  /** Переключить призраков. */
  onToggleGhosts: () => void;
  /** Снять/вернуть видимость с призрака: тот же путь, что у глаза в дереве. */
  onToggleGhost?: (id: string) => void;
  bounds: GuideMode;
  pivots: GuideMode;
  /** Текст из модулей: подстановки `{twitch.chat.message}` в текстовых объектах. */
  texts?: TextChannel;
  /**
   * Готовые цвета из модулей: `{ obj: { fill: { r, g, b } } }`. Ядро их не
   * считает, поэтому они приходят сюда и подставляются в пресет перед кадром.
   */
  colors?: Record<string, Partial<Record<ColorField, Rgba>>>;
  /**
   * Перо: контур, который сейчас рисуется. Клик по сцене ставит точку, готовая
   * точка хватается и переносится — как в графическом редакторе.
   */
  pen?: { objectId: string; itemId: string } | null;
  /**
   * Перо: точки контура; сглаживание идёт вместе с ними одним шагом истории.
   *
   * `live` — это движение мыши внутри одной тяги: запись в историю делается
   * один раз, на первом движении, а не на каждое событие.
   */
  onPenPoints?: (objectId: string, itemId: string, points: Vec2[], smoothPoints: number[], live?: boolean) => void;
  /** Перо: тяга точки закончилась (кнопка отпущена) — шаг истории закрыт. */
  onPenDragEnd?: () => void;
  /** Перо: сглаживание точки, 0…100 %. Alt+клик переключает угол и кривую. */
  onPenSmoothing?: (objectId: string, itemId: string, index: number, value: number) => void;
  /** Перо: замкнуть контур кликом по первой точке. */
  onPenClosed?: (objectId: string, itemId: string, closed: boolean) => void;
  /** Файлы, брошенные на сцену: тип объекта определится по файлу. */
  onDropFiles?: (files: FileList) => void;
  onTool: (tool: SceneTool) => void;
  onToggleGrid: () => void;
  onCycleBounds: () => void;
  onCyclePivots: () => void;
  /** Правка размера холста из подписи у артборда. */
  onCanvasSize: (width: number, height: number) => void;
  onSelect: (id: string | null, mode: SelectMode) => void;
  onSelectMany: (ids: string[], mode: "replace" | "add") => void;
  onTransform: (id:string,base?:BasePose,frame?:Affine)=>void;
  onDragStart: () => void;
  /**
   * Жест закончился. Вкладке «Состояния» нужно знать конец: пока объект тянут,
   * поза не пишется (иначе дельта от начала жеста копилась бы каждый кадр).
   */
  onDragEnd?: () => void;
  /**
   * Предпросмотр состояний: поправка к кадру объекта, пресет не меняет.
   *
   * Перекрывается только вклад слоя вкладки — `inherit`, поведение, другие слои
   * и видимость остаются кадровыми.
   */
  preview?: StatePreview | null;
  onDragObjects: (ids: string[], initial: Record<string, BasePose>, delta: { x: number; y: number }) => void;
  /**
   * Пивот ставится кликом в его новую точку: `base` — она же в мировых
   * координатах (пивот объекта и есть его `base`), картинка при этом не едет.
   */
  onPivot: (id: string, base: { x: number; y: number }, pivot: { x: number; y: number }) => void;
  onArtPaste:(id:string,clip:ArtMeshClip,scale:ArtMeshPasteScale,pose:boolean)=>void;
  onArtBatch:(meshes:ArtMeshReplacement[],inherit:boolean)=>void;
  onArtTopology:(id:string,command:ArtTopologyCommand)=>void;
  onArtMesh:(id:string,mesh:ArtDeformation,pose:ArtOffsets,regenerate?:boolean,dimensions?:{width:number;height:number})=>void;
}

type Camera = { zoom: number; x: number; y: number };
type Marquee = { shape: "rect" | "lasso"; start: Point; current: Point; points: Point[] };
type Interaction =
  | {
      type: "drag";
      ids: string[];
      start: Point;
      initial: Record<string, BasePose>;
      /** Кого выбрать, если это окажется клик без перетаскивания. */
      pending: string | null;
      moved: boolean;
      /** Ось, выбранная Shift: фиксируется один раз за жест, иначе дрожит. */
      axis?: "x" | "y" | null;
    }
  | { type: "pan"; startX: number; startY: number; camera: Camera }
  | { type: "marquee"; shape: "rect" | "lasso"; start: Point; points: Point[]; additive: boolean }
  /** Перо: тянем точку контура с номером `index`. */
  | { type: "pen"; objectId: string; itemId: string; index: number }
  | null;

/** Мировые координаты → координаты рамки объекта: там живут контуры фигуры. */
function shapePoint(object: RigObject, frame: RigFrame | null, point: Point): Point {
  const values = frame?.objects[object.id] || staticValues(object);
  const local = transformPoint(invertAffine(objectMatrix(object, values)), point.x, point.y);
  return { x: local.x + object.pivot.x * object.width, y: local.y + object.pivot.y * object.height };
}

/** Поля вокруг артборда под размытую тень. */
const ARTBOARD_PAD = 40;

const GRID_COLOR = "#8fa3ad2e";
const GRID_MAJOR = "#8fa3ad59";
const BOUNDS_COLOR = "#6fb4a3";
const BOUNDS_SELECTED = "#9be3d1";
const PIVOT_COLOR = "#e4bd7c";
const HIDDEN_COLOR = "#7d8790";

export function Scene(props: SceneProps) {
  const panelUi=usePanelUi();
  const restored=useRef(panelUi?.get<Record<string,any>>('scene.view',{})??{});
  const storedStamp=useRef(JSON.stringify(restored.current));
  const viewport = useRef<HTMLDivElement>(null);
  const canvas = useRef<HTMLCanvasElement>(null);
  const camera = useRef<Camera>(restored.current.camera??{ zoom: 0.8, x: 80, y: 40 });
  const [zoomLabel, setZoomLabel] = useState(()=>Math.round(camera.current.zoom*100));
  const assets = useRef(new SpriteAssets());
  /** Свет и нормали текущего кадра для прохода объёма. */
  const lighting = useRef(createCollector());
  const mediaAssets = useRef(new MediaAssets({visualOnly:true}));
  /** Видео-маски: маской может быть фильм, тогда видно его текущий кадр. */
  const maskMedia = useRef(new MaskMedia());
  const dirty = useRef(true);
  const interaction = useRef<Interaction>(null);
  const [artPanelOpen,setArtPanelOpen]=usePanelState('scene.artPanelOpen',true);
  const [artGenerator,setArtGenerator]=useState<false|"single"|"descendants">(false);
  const [artEdgeTool,setArtEdgeTool]=usePanelState('scene.artEdgeTool',false);
  const edgeTool=artEdgeTool&&props.tool==='deform';
  const edgeToolRef=useRef(edgeTool);edgeToolRef.current=edgeTool;
  const [artTopologyError,setArtTopologyError]=useState("");
  useEffect(()=>{setArtTopologyError("");},[props.primaryId,props.projectGeneration]);
  const [artPaste,setArtPaste]=usePanelState<ArtMeshClip|null>('scene.artPaste',null);
  const previousPasteObject=useRef(props.primaryId);
  useEffect(()=>{if(previousPasteObject.current!==props.primaryId)setArtPaste(null);previousPasteObject.current=props.primaryId;},[props.primaryId]);
  const [artReference,setArtReference]=usePanelState('scene.artReference',true);
  const [artPointTarget,setArtPointTarget]=usePanelState('scene.artPointTarget',false);
  const [transformPick,setTransformPick]=usePanelState<'move'|'marquee'|'lasso'|'brush'>('scene.transformPick','move');
  const chosenPointTool=props.tool==='transform'&&artPointTarget?transformPick:props.artSelectionTool;
  const chooseSceneTool=(next:Parameters<typeof props.onTool>[0])=>{setArtEdgeTool(false);if(props.tool==='transform'&&artPointTarget&&(next==='move'||next==='marquee'||next==='lasso'||next==='brush'))setTransformPick(next);else props.onTool(next);};
  const artBrush=!edgeTool&&(props.tool==="brush"||((props.tool==="warp"||props.tool==="deform"||props.tool==="pen"||(props.tool==='transform'&&artPointTarget))&&chosenPointTool==="brush"));
  const artPickMode=artBrush||chosenPointTool==="brush"?"move":chosenPointTool==="marquee"?"rect":chosenPointTool??"move";
  const artArea=useRef<{objectId:string;shape:"rect"|"lasso";path:Vec2[];points:ArtSelectionPoint[];previous:Set<string>;mode:"replace"|"add"|"subtract"}|null>(null);
  const [livePressure,setLivePressure]=useState(0);
  const [livePointer,setLivePointer]=useState('');
  const pressureDisplay=useRef({raw:0,effective:0,response:1,shown:0,pointerType:"",point:null as Vec2|null});
  const pressureUiFrame=useRef(0);
  useEffect(()=>()=>cancelAnimationFrame(pressureUiFrame.current),[]);
  const updatePressure=(raw:number,effective:number,point:Vec2|null,response=raw,pointerType='')=>{const current=pressureDisplay.current;current.raw=raw;current.effective=effective;current.response=response;current.pointerType=pointerType;current.point=point;if(!pressureUiFrame.current)pressureUiFrame.current=requestAnimationFrame(()=>{pressureUiFrame.current=0;setLivePressure(pressureDisplay.current.raw);setLivePointer(pressureDisplay.current.pointerType);});};
  const [artPressure,setArtPressure]=usePanelState('scene.artPressure',true);
  const [artPressureRadius,setArtPressureRadius]=usePanelState('scene.artPressureRadius',false);
  const [artPressureHardness,setArtPressureHardness]=usePanelState('scene.artPressureHardness',false);
  const [artPressureCurve,setArtPressureCurve]=usePanelState<PressureCurve>('scene.artPressureCurve',defaultPressureCurve);
  const [artHardness,setArtHardness]=usePanelState('scene.artHardness',.5);
  const [artStrength,setArtStrength]=usePanelState('scene.artStrength',1);
  const [artDynamic,setArtDynamic]=usePanelState('scene.artDynamic',false);
  const [artRadius,setArtRadius]=usePanelState('scene.artRadius',()=>Math.round(camera.current.zoom*100));
  const [artSymmetry,setArtSymmetry]=usePanelState('scene.artSymmetry',false);
  const [artSymmetryAngle,setArtSymmetryAngle]=usePanelState('scene.artSymmetryAngle',0);
  const [artAxes,setArtAxes]=useState<Record<string,{mode:'center'|'pivot'|'manual';point:Vec2}>>({});
  const [artContext,setArtContext]=useState<{x:number;y:number}|null>(null);
  const floatingPaste=useRef<{clip:ArtMeshClip;objectId:string;at:Vec2}|null>(restored.current.floatingPaste??null);
  const axisDrag=useRef<{object:RigObject;matrix:Affine;rotate:boolean;center:Vec2}|null>(null);
  const artToolRef=useRef({brush:artBrush,radius:artRadius,hardness:artHardness,strength:artStrength,pressureRadius:artPressureRadius,pressureHardness:artPressureHardness,symmetry:artSymmetry,angle:artSymmetryAngle,reference:artReference,axes:artAxes,pointTarget:artPointTarget});
  artToolRef.current={brush:artBrush,radius:artRadius,hardness:artHardness,strength:artStrength,pressureRadius:artPressureRadius,pressureHardness:artPressureHardness,symmetry:artSymmetry,angle:artSymmetryAngle,reference:artReference,axes:artAxes,pointTarget:artPointTarget};
  const edgeHighlights=useRef<string[]>([]);
  const artEdgeAnchor=useRef<{objectId:string;id:string}|null>(restored.current.edgeAnchor??null);
  const [selectionCount,setSelectionCount]=useState(0);
  const selectionCountRef=useRef(0);
  const artSelection=useRef<{objectId:string;ids:Set<string>}>({objectId:restored.current.selection?.objectId??"",ids:new Set(restored.current.selection?.ids??[])});
  const transformDrag=useRef<{object:RigObject;values:ReturnType<typeof staticValues>;zone:Affine;handle:TransformHandle;start:Vec2;ctrl:boolean}|null>(null);
  const pointPivot=useRef<{signature:string;point:Vec2}|null>(restored.current.pointPivot??null);
  const pointFrame=useRef<{bounds:PointBounds;pivot:Vec2;signature:string}|null>(null);
  const groupDrag=useRef<{object:RigObject;matrix:Affine;mode:'rest'|'pose';handle:PointHandle;start:Vec2;bounds:PointBounds;pivot:Vec2;vertices:{id:string;local:Vec2;world:Vec2}[];deform?:((p:Vec2)=>Vec2);symmetry?:{axis:number;pairs:Map<string,string>}}|null>(null);
  const artDrag=useRef<{object:RigObject;matrix:Affine;mode:"rest"|"pose";deform?:((point:Vec2)=>Vec2);vertices:Array<{id:string;start:Vec2;seed:Vec2;weight:number;distance?:number;mirrored?:boolean}>;cursor:Vec2;shape?:{itemId:string;smoothing:number[]};brush?:{pressure:boolean;pressureRadius:boolean;pressureHardness:boolean;curve:PressureCurve;travel:Vec2;dynamic:boolean;radius:number;hardness:number;strength:number;center:Vec2;angle?:number;last:Vec2;deltas:ArtOffsets};symmetry?:{axis:number;pairs:Map<string,string>}}|null>(null);
  /** Курсор в мировых координатах: по нему кисть показывает свой радиус. */
  const hover = useRef<Point | null>(null);
  const spaceDown = useRef(false);
  const initialized = useRef(!!restored.current.camera);
  const marqueeRef = useRef<Marquee | null>(null);
  // Размер холста правится прямо по подписи у артборда: подпись — HTML-кнопка
  // поверх канвы, а её положение обновляет draw() вместе с камерой.
  const sizeLabel = useRef<HTMLDivElement>(null);
  const [editingSize, setEditingSize] = useState(false);
  const [sizeDraft, setSizeDraft] = useState("");
  // Тень артборда — тяжёлый blur. Рисуем её один раз в отдельный холст и потом
  // просто растягиваем: размытие на каждом кадре заметно грузило процессор.
  const shadowRef = useRef<HTMLCanvasElement | null>(null);
  const shadowKey = useRef("");
  // Отрисовка живёт в одном rAF-цикле, поэтому берём актуальные props через ref:
  // иначе замыкание навсегда сохраняет значения первого рендера (из-за этого
  // раньше не переключалась сетка и залипало выделение).
  const propsRef = useRef(props);
  propsRef.current = props;
  const axisCenter=(object:RigObject):Vec2=>{const spec=artToolRef.current.axes[object.id];return spec?.mode==='manual'?spec.point:spec?.mode==='pivot'?{x:object.pivot.x*object.width,y:object.pivot.y*object.height}:{x:object.width/2,y:object.height/2};};
  const commitArtTopology=(id:string,command:ArtTopologyCommand)=>{const object=propsRef.current.preset.objects.find(o=>o.id===id);propsRef.current.onArtTopology(id,{...command,...(object&&artToolRef.current.symmetry?{symmetry:{angle:artToolRef.current.angle,center:axisCenter(object)}}:{})});};
  const startFloatingPaste=()=>{const clip=heldArtMesh(),id=propsRef.current.primaryId;if(!clip||!id)return;floatingPaste.current={clip,objectId:id,at:artClipCenter(clip)};setArtContext(null);markDirty();};
  const finishArtDrag=()=>{
    updatePressure(0,0,null);
    const drag=artDrag.current;if(!drag)return;artDrag.current=null;
    if(drag.shape)propsRef.current.onPenDragEnd?.();else propsRef.current.onDragEnd?.();
  };
  const applyArtDrag=(drag:NonNullable<typeof artDrag.current>,mesh:ArtDeformation,pose:ArtOffsets)=>{
    try{
      if(drag.shape)propsRef.current.onPenPoints?.(drag.object.id,drag.shape.itemId,mesh.vertices.map(v=>v.rest),drag.shape.smoothing,true);
      else propsRef.current.onArtMesh(drag.object.id,drag.mode==="rest"?rebuildArtTriangles(mesh):mesh,pose);
      setArtTopologyError("");
    }catch(error){setArtTopologyError(error instanceof Error?error.message:"Невозможно перестроить сетку.");}
  };
  useEffect(()=>{
    const finish=()=>{axisDrag.current=null;if(groupDrag.current){const d=groupDrag.current;groupDrag.current=null;if(d.handle!=='pivot')propsRef.current.onDragEnd?.();}if(transformDrag.current){transformDrag.current=null;propsRef.current.onDragEnd?.();}artEdgeAnchor.current=null;artArea.current=null;markDirty();if(artDrag.current)finishArtDrag();};
    window.addEventListener("blur",finish);
    return ()=>{window.removeEventListener("blur",finish);finish();};
  },[]);

  useEffect(()=>{
    const cancel=(event:KeyboardEvent)=>{if(event.key==='Escape'&&floatingPaste.current){floatingPaste.current=null;markDirty();event.preventDefault();event.stopImmediatePropagation();return;}if(event.key==="Escape"&&artArea.current){artArea.current=null;markDirty();event.preventDefault();event.stopImmediatePropagation();}};
    window.addEventListener("keydown",cancel,true);return ()=>window.removeEventListener("keydown",cancel,true);
  },[]);

  useEffect(()=>{
    const key=(event:KeyboardEvent)=>{
      const current=propsRef.current;
      if(edgeToolRef.current&&event.key==='Escape'&&!(event.target as HTMLElement)?.closest('input,textarea,select,[contenteditable=true]')){artEdgeAnchor.current=null;setArtEdgeTool(false);markDirty();event.preventDefault();event.stopImmediatePropagation();return;}
      if(!event.ctrlKey&&!event.metaKey&&['move','marquee','lasso','brush'].includes(toolForCode(event.code)??'')&&!(event.target as HTMLElement)?.closest('input,textarea,select,[contenteditable=true]'))setArtEdgeTool(false);
      if(event.key==='Escape'&&floatingPaste.current){floatingPaste.current=null;setArtContext(null);markDirty();event.preventDefault();event.stopImmediatePropagation();return;}
      if((event.ctrlKey||event.metaKey)&&event.code==='KeyA'&&(event.target as HTMLElement)?.closest('.scene-viewport')&&!['deform','warp','brush'].includes(current.tool)&&!(current.tool==='transform'&&artToolRef.current.pointTarget)){event.preventDefault();event.stopImmediatePropagation();current.onSelectMany(current.preset.objects.map(o=>o.id),'replace');return;}
      if(current.tool!=="deform"&&current.tool!=="warp"&&current.tool!=="brush"&&!(current.tool==="transform"&&artToolRef.current.pointTarget))return;
      if((event.target as HTMLElement)?.closest("input,textarea,select,[contenteditable=true]"))return;
      if((event.ctrlKey||event.metaKey)&&["KeyZ","KeyY"].includes(event.code))artEdgeAnchor.current=null;
      if(!(event.target as HTMLElement)?.closest(".scene-viewport"))return;
      if((event.ctrlKey||event.metaKey)&&event.code==='KeyA'){const object=current.preset.objects.find(o=>o.id===current.primaryId);if(object?.artMesh){artSelection.current={objectId:object.id,ids:new Set(object.artMesh.vertices.map(v=>v.id))};event.preventDefault();event.stopImmediatePropagation();markDirty();}return;}
      if((event.ctrlKey||event.metaKey)&&['KeyC','KeyX','KeyV'].includes(event.code)){
        const object=current.preset.objects.find(o=>o.id===current.primaryId);if(!object)return;
        event.preventDefault();event.stopImmediatePropagation();
        if(event.code==='KeyV'){if(current.tool==='deform')startFloatingPaste();return;}
        if(object.artMesh&&artSelection.current.objectId===object.id&&artSelection.current.ids.size){const copied=new Set(artSelection.current.ids);if(event.code==='KeyX'&&artToolRef.current.symmetry){const pairs=artSymmetryPairs(object.artMesh,{angle:artToolRef.current.angle,center:axisCenter(object)});for(const id of copied){const other=pairs.get(id);if(other)copied.add(other);}}holdArtSelection(object,copied);if(event.code==='KeyX'&&current.tool==='deform'){commitArtTopology(object.id,{type:'remove',ids:[...artSelection.current.ids],rebuild:true});artSelection.current.ids.clear();startFloatingPaste();}markDirty();}return;
      }
      if(current.tool==='transform'&&artToolRef.current.pointTarget&&!event.ctrlKey&&!event.metaKey&&!event.altKey){const pick=({KeyV:'move',KeyM:'marquee',KeyL:'lasso',KeyB:'brush'} as const)[event.code as 'KeyV'|'KeyM'|'KeyL'|'KeyB'];if(pick){setTransformPick(pick);event.preventDefault();event.stopImmediatePropagation();return;}}
      if(event.code!=="Delete"&&event.code!=="Backspace")return;
      event.preventDefault();event.stopImmediatePropagation();
      const selection=artSelection.current;
      if(current.tool==="deform"&&selection.objectId===current.primaryId&&selection.ids.size){commitArtTopology(selection.objectId,{type:"remove",rebuild:true,ids:[...selection.ids]});selection.ids.clear();markDirty();}
    };
    window.addEventListener("keydown",key,true);return()=>window.removeEventListener("keydown",key,true);
  },[]);
  useEffect(()=>{if(!artContext)return;const close=(e:KeyboardEvent)=>{if(e.key==='Escape'){setArtContext(null);e.preventDefault();e.stopImmediatePropagation();}};const outside=(e:PointerEvent)=>{if(!(e.target as Element)?.closest('.artmesh-context'))setArtContext(null);};window.addEventListener('keydown',close,true);window.addEventListener('pointerdown',outside,true);return()=>{window.removeEventListener('keydown',close,true);window.removeEventListener('pointerdown',outside,true);};},[artContext]);
  const lastPaste=useRef(props.primaryId);useEffect(()=>{if(lastPaste.current===props.primaryId)return;lastPaste.current=props.primaryId;floatingPaste.current=null;axisDrag.current=null;setArtContext(null);},[props.primaryId]);
  const lastPivot=useRef([props.primaryId,props.tool,artPointTarget]);useEffect(()=>{const next=[props.primaryId,props.tool,artPointTarget];if(next.every((v,i)=>v===lastPivot.current[i]))return;lastPivot.current=next;pointPivot.current=null;markDirty();},[props.primaryId,props.tool,artPointTarget]);
  const lastEdge=useRef([props.primaryId,props.tool,artPickMode,edgeTool]);useEffect(()=>{const next=[props.primaryId,props.tool,artPickMode,edgeTool];if(next.every((v,i)=>v===lastEdge.current[i]))return;lastEdge.current=next;artEdgeAnchor.current=null;artArea.current=null;markDirty();},[props.primaryId,props.tool,artPickMode,edgeTool]);
  useEffect(()=>{
    const release=(event:KeyboardEvent)=>{if(event.key==="Control"||event.key==="Meta"){artEdgeAnchor.current=null;edgeHighlights.current=[];markDirty();}};
    window.addEventListener("keyup",release);return()=>window.removeEventListener("keyup",release);
  },[]);

  // Отрисовка по требованию: постоянного rAF-цикла больше нет (он грузил
  // процессор в простое), но любая правка или новый кадр планирует ровно один
  // кадр отрисовки.
  const loop = useRef<{ request: () => void; stop: () => void } | null>(null);
  const saveView=()=>{if(!panelUi)return;const view={camera:camera.current,selection:{objectId:artSelection.current.objectId,ids:[...artSelection.current.ids]},pointPivot:pointPivot.current,edgeAnchor:artEdgeAnchor.current,floatingPaste:floatingPaste.current};const stamp=JSON.stringify(view);if(stamp!==storedStamp.current){storedStamp.current=stamp;panelUi.set('scene.view',view);}};
  const markDirty = (reason="interaction") => {
    const count=artSelection.current.objectId===propsRef.current.primaryId?artSelection.current.ids.size:0;if(count!==selectionCountRef.current){selectionCountRef.current=count;setSelectionCount(count);}
    saveView();
    countSceneWake(reason);
    dirty.current = true;
    loop.current?.request();
  };

  /**
   * Кадр для хит-тестов и ручек — с тем же изгибом детей, что и отрисовка.
   *
   * Иначе ребёнок, которого гнёт родитель, рисовался бы в одном месте, а
   * ловился мышью в другом.
   */
  const liveFrame = (preset: RigPreset): RigFrame | null =>
    previewFrame(propsRef.current.frameRef.current, preset.objects, propsRef.current.preview);

  /**
   * Живые правки мышью (точка пера, угол деформации, перенос объектов).
   *
   * Мышь с высоким поллингом шлёт события чаще кадров, а каждая правка — это
   * новый пресет и перерисовка всего дерева React. Поэтому пачка движений
   * склеивается в одну правку на кадр: берётся последнее положение курсора.
   */
  const live = useRef<{ task: (() => void) | null; frame: number }>({ task: null, frame: 0 });
  const queueLive = (task: () => void) => {
    const slot = live.current;
    slot.task = task;
    if (slot.frame) return;
    slot.frame = requestAnimationFrame(() => {
      slot.frame = 0;
      const pending = slot.task;
      slot.task = null;
      pending?.();
    });
  };
  /** Выполнить отложенную правку сразу: отпускание кнопки не должно её терять. */
  const flushLive = () => {
    const slot = live.current;
    if (slot.frame) {
      cancelAnimationFrame(slot.frame);
      slot.frame = 0;
    }
    const pending = slot.task;
    slot.task = null;
    pending?.();
  };

  useEffect(()=>panelUi?.subscribe(()=>{const view=panelUi.get<Record<string,any>>('scene.view',{}),stamp=JSON.stringify(view);if(stamp===storedStamp.current)return;storedStamp.current=stamp;if(view.camera){camera.current=view.camera;setZoomLabel(Math.round(view.camera.zoom*100));initialized.current=true;}if(view.selection)artSelection.current={objectId:view.selection.objectId,ids:new Set(view.selection.ids)};pointPivot.current=view.pointPivot??null;artEdgeAnchor.current=view.edgeAnchor??null;floatingPaste.current=view.floatingPaste??null;markDirty();}),[panelUi]);
  const setCamera = (next: Camera) => {
    camera.current = next;
    setZoomLabel(Math.round(next.zoom * 100));
    markDirty();
  };

  const draw = () => {
    // Свёрнутое или скрытое окно не рисуем вовсе: кадры всё равно не видны, а
    // каждый из них — работа процессора и память под композитный кадр. Кадры
    // движка при этом продолжают идти, поэтому сцену разбудим на возвращении.
    if (typeof document !== "undefined" && document.hidden) {
      dirty.current = true;
      return;
    }
    const endRenderProfile=enterRenderStage("scene");
    try {
    const drawStarted=performance.now();
    const element = canvas.current;
    const host = viewport.current;
    if (!element || !host) return;
    const current = propsRef.current;
    const width = host.clientWidth;
    const height = host.clientHeight;
    if (width < 1 || height < 1) return;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    const pixelWidth = Math.round(width * dpr);
    const pixelHeight = Math.round(height * dpr);
    if (element.width !== pixelWidth || element.height !== pixelHeight) {
      element.width = pixelWidth;
      element.height = pixelHeight;
    }
    const ctx = element.getContext("2d");
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    ctx.fillStyle = "#14171b";
    ctx.fillRect(0, 0, width, height);

    const { zoom, x, y } = camera.current;
    const preset = current.preset;
    // Предпросмотр состояний живёт только в кадре: пресет не меняется, поэтому
    // сцена и вкладка не спорят, а объект остаётся на своём месте в данных.
    const previewed = current.tool==="deform"?{...preset,objects:preset.objects.map(o=>o.id===current.primaryId?{...o,artPose:{}}:o)}:preset;
    // Веса из кадра плюс замена только выбранного слоя предпросмотра.
    const meshPoints = artFramePoints(preset,current.frameRef.current,undefined,current.preview);
    if(current.tool==="deform"&&current.primaryId)meshPoints.set(current.primaryId,{});
    // Кадр с изгибом детей: сетка родителя двигает и то, что на ней висит.
    const frame = previewFrame(current.frameRef.current, preset.objects, current.preview);
    const colors = current.colors;
    ctx.save();
    ctx.translate(x, y);
    ctx.scale(zoom, zoom);
    const board = artboard();
    ctx.drawImage(board.image, -ARTBOARD_PAD, -ARTBOARD_PAD);
    drawTransparency(ctx, preset.canvas.width, preset.canvas.height);
    if (current.showGrid) drawGrid(ctx, preset.canvas.width, preset.canvas.height, zoom);

    // Медиа живёт по кадру: команды, громкость, пауза. Синхронизация идёт до
    // отрисовки, чтобы видео показало именно текущий кадр.
    mediaAssets.current.sync(resolveObjectData(preset,frame), frame);
    maskMedia.current.sync(maskSources(preset));
    resetCollector(lighting.current);
    // Цвета из модулей подставляются в копию пресета: свет, фигуры, текст и
    // материал уже читают цвет из объекта, поэтому менять их код не нужно.
    const resolved=resolveObjectData(previewed,frame);
    const shown = colors ? applyColors(resolved, colors) : resolved;
    const preparedMeshes=prepareRigMeshes(shown,frame,meshPoints);
    const reference=shown.objects.find(o=>o.id===current.primaryId);
    if(current.tool==="deform"&&artToolRef.current.reference&&reference&&!disabledIds(shown.objects).has(reference.id)){
      // Editor tracing reference only; never sent to overlay or ambient sampler.
      ctx.save();ctx.globalAlpha=.25;
      const source={...reference,parentId:null,mask:undefined,artMesh:undefined,artPose:undefined,base:{...reference.base,opacity:1,visible:1}};
      const sourceValues={...(frame?.objects[reference.id]??staticValues(reference)),visible:1,opacity:1};
      drawRig(ctx,{...shown,objects:[source]},frame?{...frame,objects:{...frame.objects,[reference.id]:sourceValues}}:null,assets.current,{lineScale:zoom,media:mediaAssets.current,placeholders:true});
      ctx.restore();
    }
    drawRig(ctx, shown, frame, assets.current, {
      preparedMeshes,
      placeholders: true, lineScale: zoom, ghosts: current.ghosts,
      media: mediaAssets.current, texts: current.texts, maskMedia: maskMedia.current,
      lighting: lighting.current,
      environment: shown.environment,
      meshPoints,
    });
    // Объём от карт нормалей считается внутри drawRig: каждый объект получает
    // свой объём в своём слое, поэтому верхние слои его перекрывают.
    //
    // Замер для ambient — второй проход по тому же кадру, но маленький и без
    // интерфейса: сетка, выделение и серый фон вокруг артборда в средний цвет
    // попасть не должны. Просим его только пока включён модуль «Свет из экрана».
    drawGuides(ctx, shown, frame, zoom, current.bounds, current.pivots, current.selectedIds);
    drawSelection(ctx, shown, frame, zoom, current.selectedIds, current.primaryId, current.tool === "pivot");
    // Одна топология: показ базы либо деформированных вершин.
    const showPose = current.tool === "warp"||current.tool==="brush"||(current.tool==="transform"&&artToolRef.current.pointTarget);
    const showRest = current.tool === "deform";
    const artTarget=previewed.objects.find(o=>o.id===current.primaryId);
    if(artTarget?.artMesh&&(showPose||showRest))drawArtEditor(ctx,{...artTarget,artPose:addArtOffsets(artTarget.artPose,meshPoints.get(artTarget.id))},frame?.objects[artTarget.id]??staticValues(artTarget),zoom,showRest,createParentMeshTransforms(previewed,frame,meshPoints)?.(artTarget),edgeToolRef.current?new Set(edgeHighlights.current):artSelection.current.objectId===artTarget.id?artSelection.current.ids:undefined);
    pointFrame.current=null;
    if(!edgeToolRef.current&&artTarget?.artMesh&&(showPose||showRest)&&!artToolRef.current.brush&&artSelection.current.objectId===artTarget.id&&artSelection.current.ids.size>=2){
      const matrix=objectMatrix(artTarget,frame?.objects[artTarget.id]??staticValues(artTarget)),deform=createParentMeshTransforms(previewed,frame,meshPoints)?.(artTarget),pose=addArtOffsets(artTarget.artPose,meshPoints.get(artTarget.id));
      const selected=artTarget.artMesh.vertices.filter(v=>artSelection.current.ids.has(v.id));
      const world=selected.map(v=>{const p=showRest?v.rest:artPosition(v,pose),q=deform?deform(p):p;return transformPoint(matrix,q.x-artTarget.pivot.x*artTarget.width,q.y-artTarget.pivot.y*artTarget.height);});
      const bounds=artPointBounds(world)!,signature=artTarget.id+selected.map(v=>v.id).sort().join('|');
      const pivot=pointPivot.current?.signature===signature?pointPivot.current.point:{x:(bounds.left+bounds.right)/2,y:(bounds.top+bounds.bottom)/2};
      pointFrame.current={bounds,pivot,signature};
      ctx.save();ctx.strokeStyle="#a8caff";ctx.fillStyle="#1c2838";ctx.lineWidth=1/zoom;ctx.setLineDash([4/zoom,3/zoom]);ctx.strokeRect(bounds.left,bounds.top,bounds.right-bounds.left,bounds.bottom-bounds.top);ctx.setLineDash([]);
      for(const h of pointHandles(bounds,zoom,pivot)){ctx.beginPath();if(h.kind==='rotate'||h.kind==='pivot')ctx.arc(h.point.x,h.point.y,4/zoom,0,Math.PI*2);else ctx.rect(h.point.x-3/zoom,h.point.y-3/zoom,6/zoom,6/zoom);ctx.fill();ctx.stroke();}ctx.restore();
    }
    const paste=floatingPaste.current;
    if(paste&&artTarget?.id===paste.objectId){const ghost=editArtTopology({...artTarget,artMesh:undefined,artPose:undefined},{type:'paste',clip:paste.clip,at:paste.at,...(artToolRef.current.symmetry?{symmetry:{angle:artToolRef.current.angle,center:axisCenter(artTarget)}}:{})});ctx.save();ctx.globalAlpha=.65;drawArtEditor(ctx,ghost,frame?.objects[artTarget.id]??staticValues(artTarget),zoom,true);ctx.restore();}
    const area=artArea.current;
    if(area&&area.path.length>1){
      ctx.save();ctx.strokeStyle="#f0d77a";ctx.fillStyle="#f0d77a18";ctx.lineWidth=1/zoom;ctx.setLineDash([5/zoom,3/zoom]);ctx.beginPath();
      if(area.shape==="rect"){
        const first=area.path[0],last=area.path[area.path.length-1];ctx.rect(first.x,first.y,last.x-first.x,last.y-first.y);
      }else{area.path.forEach((p,i)=>{if(i)ctx.lineTo(p.x,p.y);else ctx.moveTo(p.x,p.y);});ctx.closePath();}
      ctx.fill();ctx.stroke();ctx.restore();
    }
    if(artTarget&&artToolRef.current.symmetry){
      const radians=artToolRef.current.angle*Math.PI/180;
      const matrix=objectMatrix(artTarget,frame?.objects[artTarget.id]??staticValues(artTarget));
      ctx.save();ctx.strokeStyle="#d6a2ed";ctx.lineWidth=1/zoom;ctx.setLineDash([5/zoom,4/zoom]);ctx.beginPath();
      for(let i=0;i<=32;i++){
        const length=Math.max(Math.hypot(artTarget.width,artTarget.height)*2,2000)*(i/32-.5);
        const center=axisCenter(artTarget);
        const source={x:center.x-Math.sin(radians)*length,y:center.y+Math.cos(radians)*length};
        const world=transformPoint(matrix,source.x-artTarget.pivot.x*artTarget.width,source.y-artTarget.pivot.y*artTarget.height);
        if(i)ctx.lineTo(world.x,world.y);else ctx.moveTo(world.x,world.y);
      }ctx.stroke();ctx.setLineDash([]);
      const center=axisCenter(artTarget),world=transformPoint(matrix,center.x-artTarget.pivot.x*artTarget.width,center.y-artTarget.pivot.y*artTarget.height);
      const tip=transformPoint(matrix,center.x-Math.sin(radians)*60-artTarget.pivot.x*artTarget.width,center.y+Math.cos(radians)*60-artTarget.pivot.y*artTarget.height);
      for(const p of [world,tip]){ctx.beginPath();ctx.arc(p.x,p.y,5/zoom,0,Math.PI*2);ctx.fillStyle="#d6a2ed";ctx.fill();}ctx.restore();
    }
    if(artToolRef.current.brush&&hover.current){
      const pressure=pressureDisplay.current;pressure.shown+=(pressure.effective-pressure.shown)*.3;
      if(Math.abs(pressure.effective-pressure.shown)>.005)loop.current?.request();
      ctx.save();const radius=artToolRef.current.radius*(artToolRef.current.pressureRadius&&pressure.pointerType==='pen'?pressure.response:1),hardness=Math.min(.999,artToolRef.current.pressureHardness&&pressure.pointerType==='pen'?pressure.response:artToolRef.current.hardness);if(radius>0){const gradient=ctx.createRadialGradient(hover.current.x,hover.current.y,0,hover.current.x,hover.current.y,radius);gradient.addColorStop(0,`rgba(130,213,193,${pressure.shown*.3})`);for(let i=1;i<=8;i++){const position=hardness+(1-hardness)*i/8;gradient.addColorStop(position,`rgba(130,213,193,${pressure.shown*.3*artBrushWeight(position,1,hardness)})`);}ctx.fillStyle=gradient;ctx.beginPath();ctx.arc(hover.current.x,hover.current.y,radius,0,Math.PI*2);ctx.fill();}
      if(pressure.point&&artDrag.current?.brush&&!artDrag.current.brush.dynamic){ctx.setLineDash([4/zoom,4/zoom]);ctx.strokeStyle='#82d5c180';ctx.beginPath();ctx.arc(pressure.point.x,pressure.point.y,artToolRef.current.radius,0,Math.PI*2);ctx.moveTo(hover.current.x,hover.current.y);ctx.lineTo(pressure.point.x,pressure.point.y);ctx.stroke();ctx.setLineDash([]);}
      ctx.strokeStyle="#b3e5db";ctx.lineWidth=1/zoom;ctx.beginPath();ctx.arc(hover.current.x,hover.current.y,radius,0,Math.PI*2);ctx.stroke();
      if(artTarget&&artToolRef.current.symmetry){
        const matrix=objectMatrix(artTarget,frame?.objects[artTarget.id]??staticValues(artTarget)),p=artEditorPoint(artTarget,hover.current,matrix);
        const center=axisCenter(artTarget),reflected=reflectArtVector({x:p.x-center.x,y:p.y-center.y},artToolRef.current.angle);
        const world=transformPoint(matrix,reflected.x+center.x-artTarget.pivot.x*artTarget.width,reflected.y+center.y-artTarget.pivot.y*artTarget.height);
        ctx.setLineDash([4/zoom,3/zoom]);ctx.beginPath();ctx.arc(world.x,world.y,radius,0,Math.PI*2);ctx.stroke();
      }
      ctx.restore();
    }
    if(current.tool==="transform"&&!artToolRef.current.pointTarget&&artTarget){
      const zone=worldZone(artTarget,frame?.objects[artTarget.id]??staticValues(artTarget));
      ctx.save();ctx.strokeStyle="#62d6ed";ctx.fillStyle="#17252c";ctx.lineWidth=1.5/zoom;
      ctx.beginPath();for(const [i,p] of [[0,0],[1,0],[1,1],[0,1]].entries()){const q=transformPoint(zone,p[0],p[1]);if(i)ctx.lineTo(q.x,q.y);else ctx.moveTo(q.x,q.y);}ctx.closePath();ctx.stroke();
      for(const h of transformHandles(zone,zoom)){if(h.stem){ctx.beginPath();ctx.moveTo(h.stem.x,h.stem.y);ctx.lineTo(h.point.x,h.point.y);ctx.stroke();}ctx.beginPath();if(h.kind==="rotate")ctx.arc(h.point.x,h.point.y,4/zoom,0,Math.PI*2);else ctx.rect(h.point.x-3/zoom,h.point.y-3/zoom,6/zoom,6/zoom);ctx.fill();ctx.stroke();}ctx.restore();
    }
    drawShapeOutlines(ctx, previewed, frame, zoom, current.selectedIds);
    if (current.pen) drawPen(ctx, previewed, frame, current.pen, zoom, true);
    else if(artToolRef.current.brush&&artTarget?.shape&&!artTarget.artMesh){const item=artTarget.shape.items.find(item=>item.points.length>0);if(item)drawPen(ctx,previewed,frame,{objectId:artTarget.id,itemId:item.id},zoom,true);}
    if (current.tool === "marquee" || current.tool === "lasso") drawHiddenOutlines(ctx, previewed, zoom);

    ctx.strokeStyle = "#454d57";
    ctx.lineWidth = 1 / zoom;
    ctx.strokeRect(0, 0, preset.canvas.width, preset.canvas.height);
    ctx.restore();

    const label = sizeLabel.current;
    if (label) {
      label.style.left = `${Math.max(6, x + 2)}px`;
      label.style.top = `${Math.max(2, y - 24)}px`;
    }
    drawMarquee(ctx, marqueeRef.current);
    countDraw(performance.now()-drawStarted);
    // Видео меняется само по себе: пока оно играет, просим следующий кадр.
    // Видео-маска тоже живая — иначе «окно» застыло бы на первом кадре.
    if (mediaAssets.current.active() || maskMedia.current.active()) markDirty();
    } finally { endRenderProfile?.(); }
  };

  /** Артборд с тенью, нарисованный один раз на изменение размера сцены. */
  const artboard = (): { image: HTMLCanvasElement } => {
    const { width, height } = propsRef.current.preset.canvas;
    const key = `${width}x${height}`;
    if (shadowRef.current && shadowKey.current === key) return { image: shadowRef.current };
    const canvas = document.createElement("canvas");
    canvas.width = Math.max(1, Math.round(width + ARTBOARD_PAD * 2));
    canvas.height = Math.max(1, Math.round(height + ARTBOARD_PAD * 2));
    const context = canvas.getContext("2d");
    if (context) {
      context.shadowColor = "#00000055";
      context.shadowBlur = 26;
      context.shadowOffsetY = 8;
      context.fillStyle = "#24292f";
      context.fillRect(ARTBOARD_PAD, ARTBOARD_PAD, width, height);
    }
    shadowRef.current = canvas;
    shadowKey.current = key;
    return { image: canvas };
  };

  const fit = () => {
    const element = viewport.current;
    if (!element) return;
    const width = element.clientWidth;
    const height = element.clientHeight;
    const { canvas: scene } = props.preset;
    const zoom = Math.max(0.05, Math.min((width - 70) / scene.width, (height - 70) / scene.height, 2));
    setCamera({ zoom, x: (width - scene.width * zoom) / 2, y: (height - scene.height * zoom) / 2 });
  };

  /** Принять введённый размер; мусор и значения вне диапазона просто отбрасываем. */
  const applyCanvasSize = () => {
    const size = parseCanvasSize(sizeDraft);
    setEditingSize(false);
    markDirty();
    if (!size) return;
    const current = propsRef.current.preset.canvas;
    if (sameCanvasSize(size, { width: current.width, height: current.height })) return;
    propsRef.current.onCanvasSize(size.width, size.height);
  };


  useEffect(() => {
    const element = viewport.current;
    if (!element) return;
    const observer = new ResizeObserver(() => {
      if (!initialized.current && element.clientWidth > 0) {
        initialized.current = true;
        fit();
      }
      markDirty();
      // Рисуем сразу в колбэке: ResizeObserver вызывается до paint, поэтому
      // браузер не успевает растянуть старый битмап под новую ширину.
      draw();
    });
    observer.observe(element);
    return () => observer.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);



  // Цвет из модуля меняется по времени (30 раз в секунду), поэтому каждый его
  // новый набор — это новый кадр. Правка самого пресета перерисовку уже зовёт.
  useEffect(() => {
    markDirty("colors");
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.colors]);

  const imageKey = props.preset.objects.map((object) => object.image).filter(Boolean).join("|");
  useEffect(() => {
    assets.current.sync(props.preset.objects);
    retainLightingSources(props.preset);
    markDirty();
  }, [imageKey, props.preset, props.preset.objects]);

  useEffect(() => assets.current.onChange(() => { markDirty("assets"); }), []);
  // Замер для ambient нужен и в простое (стоп, расстановка), когда кадров нет:
  // просьба о замере сама будит отрисовку, иначе свет замирал бы до движения мыши.
  // Файлы из хранилища читаются асинхронно: когда картинка появилась,
  // спрайт нужно поставить в очередь декодирования и перерисовать сцену.
  useEffect(() => onAssetsChanged(() => {
    assets.current.sync(propsRef.current.preset.objects);
    markDirty();
  }), []);
  useEffect(() => () => {
    assets.current.dispose();
    mediaAssets.current.dispose();
    maskMedia.current.dispose();
    if (shadowRef.current) {
      shadowRef.current.width = 0;
      shadowRef.current.height = 0;
      shadowRef.current = null;
    }
    disposeLighting();
  }, []);

  useEffect(() => {
    markDirty("scene-props");
  }, [artHardness, artStrength, artPressureRadius, artPressureHardness, props.preset, props.selectedIds, props.primaryId, props.showGrid, props.tool, props.bounds, props.pivots, props.ghosts, props.pen, props.preview, artBrush, artRadius, artSymmetry, artSymmetryAngle, artReference, artAxes, artPointTarget]);

  useEffect(() => {
    const keyDown = (event: KeyboardEvent) => {
      if (event.code === "Space" && !(event.target instanceof HTMLInputElement) && !(event.target instanceof HTMLTextAreaElement)) {
        spaceDown.current = true;
      }
      if (event.key === "Escape" && interaction.current?.type === "marquee") {
        interaction.current = null;
        marqueeRef.current = null;
        markDirty();
      }
    };
    const keyUp = (event: KeyboardEvent) => { if (event.code === "Space") spaceDown.current = false; };
    window.addEventListener("keydown", keyDown);
    window.addEventListener("keyup", keyUp);
    return () => { window.removeEventListener("keydown", keyDown); window.removeEventListener("keyup", keyUp); };
  }, []);

  useEffect(() => {
    const wake = () => { if (!document.hidden) markDirty(); };
    document.addEventListener("visibilitychange", wake);
    return () => document.removeEventListener("visibilitychange", wake);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    const render = createOnDemandLoop(() => {
      dirty.current = false;
      draw();
    });
    loop.current = render;
    // Новый кадр от движка — повод перерисовать; нет кадров — цикл спит.
    let previousFrame: RigFrame | null = null;
    const unsubscribe = onFrameProduced(() => {
      const frame = propsRef.current.frameRef.current;
      // The engine can keep ticking (audio, scripts, OBS) without making this
      // window repaint identical pixels. Video/mask playback must still advance.
      const changed = !sameVisualFrame(previousFrame, frame);
      previousFrame = frame;
      if (changed || mediaAssets.current.active() || maskMedia.current.active()) {
        countSceneWake(changed?"frame-changed":"media");render.request();
      }
    });
    if (dirty.current) render.request();
    return () => {
      unsubscribe();
      render.stop();
      loop.current = null;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const screenPoint = (event: { clientX: number; clientY: number }) => {
    const rect = canvas.current!.getBoundingClientRect();
    return { x: event.clientX - rect.left, y: event.clientY - rect.top };
  };
  const scenePoint = (event: { clientX: number; clientY: number }) => {
    const point = screenPoint(event);
    return {
      x: (point.x - camera.current.x) / camera.current.zoom,
      y: (point.y - camera.current.y) / camera.current.zoom,
    };
  };

  // Some pen stacks expose pressure-only updates as pointerrawupdate. This is
  // visual feedback only; geometry still follows the normal pointer stream.
  useEffect(()=>{const el=canvas.current;if(!el||!artBrush)return;const raw=(event:PointerEvent)=>{if(event.pointerType!=="pen")return;const value=brushPressure(event),point=scenePoint(event),response=pressureResponse(value,artPressureCurve);updatePressure(value,artPressure?response:artStrength,point,response,event.pointerType);hover.current=point;markDirty();};el.addEventListener('pointerrawupdate',raw as EventListener);return()=>el.removeEventListener('pointerrawupdate',raw as EventListener);},[artBrush,artPressure,artStrength,artPressureCurve]);

  /**
   * Выделенная группа, внутри чьей рамки оказалась точка.
   *
   * Группа не рисуется, поэтому по пикселям её не поймать: рамка считается по
   * детям (`groupBounds`). Нужна ровно для перетаскивания — клик по пустому
   * месту внутри группы выделение не меняет.
   */
  const groupAt = (point: { x: number; y: number }): string | null => {
    const current = propsRef.current;
    const shown = resolveObjectData(current.preset,current.frameRef.current);
    const order = orderedObjects(shown, previewFrame(current.frameRef.current, shown.objects, current.preview));
    const position = new Map(order.map((object, index) => [object.id, index]));
    // Верх группы — самый верхний её потомок: он и есть её «пиксель».
    const top = (id: string) => Math.max(-1, ...subtreeIds(shown.objects, [id]).map((child) => position.get(child) ?? -1));
    let best: string | null = null;
    let bestTop = -1;
    for (const object of shown.objects) {
      if (object.kind !== "group" || object.enabled === false) continue;
      const box = groupBounds(shown, object.id);
      if (!box || box.length < 3 || !pointInPolygon(point, box)) continue;
      const height = top(object.id);
      if (height > bestTop) { best = object.id; bestTop = height; }
    }
    return best;
  };

  /**
   * Кто отвечает за нажатие: группа-контейнер или спрайт.
   *
   * Группа ловит мышь своим габаритом, поэтому объект, который лежит **за ней**,
   * внутри габарита больше не тянется — его выбирают кликом вне группы или в
   * дереве. Свои дети и то, что рисуется выше группы, остаются важнее: это её
   * картинка и то, что лежит перед ней.
   */
  const containerAt = (point: { x: number; y: number }, hit: RigObject | null): string | null => {
    const group = groupAt(point);
    if (!group) return null;
    const current = propsRef.current;
    if (hit) {
      // Спрайт — потомок группы: это её пиксель, он и отвечает.
      if (subtreeIds(current.preset.objects, [group]).includes(hit.id)) return null;
      const shown = resolveObjectData(current.preset,current.frameRef.current);
      const order = orderedObjects(shown, previewFrame(current.frameRef.current, shown.objects, current.preview));
      const position = new Map(order.map((object, index) => [object.id, index]));
      const top = Math.max(-1, ...subtreeIds(shown.objects, [group]).map((child) => position.get(child) ?? -1));
      // Спрайт рисуется выше группы — он и впереди.
      if ((position.get(hit.id) ?? -1) > top) return null;
    }
    return group;
  };

  const hitTest = (point: { x: number; y: number }, accept?: (object: RigObject) => boolean): RigObject | null => {
    const current = propsRef.current;
    const frame = previewFrame(current.frameRef.current, current.preset.objects, current.preview);
    const shown = resolveObjectData(current.preset,current.frameRef.current);
    const inheritedFor=createParentMeshTransforms(shown,frame,artFramePoints(shown,frame,undefined,current.preview));
    const disabled=disabledIds(shown.objects);
    const selected = shown.objects.find((item) => item.id === current.primaryId);
    if (selected?.kind === "shape" && !disabled.has(selected.id) && (!accept || accept(selected))) {
      const values = frame?.objects[selected.id] || staticValues(selected);
      const box=selected.shape?shapeContentBounds(selected.shape):null;
      const center = transformPoint(objectMatrix(selected, values),box?box.x+box.width/2-selected.pivot.x*selected.width:0,box?box.y+box.height/2-selected.pivot.y*selected.height:0);
      if (box && values.visible !== 0 && Math.hypot(point.x - center.x, point.y - center.y) <= 10 / camera.current.zoom) return selected;
    }
    const ordered = orderedObjects(shown, frame);
    for (let index = ordered.length - 1; index >= 0; index -= 1) {
      const object = ordered[index];
      if (accept && !accept(object)) continue;
      // Невидимая фигура-маска не должна перехватывать клики у спрайтов под
      // собой: её видно в дереве, там же она и выбирается.
      if (object.kind === "shape" && object.shape?.draw === false) continue;
      if(disabled.has(object.id))continue;
      const values = frame?.objects[object.id] || staticValues(object);
      // Призрак виден на сцене, значит по нему можно и щёлкнуть: иначе
      // полупрозрачный спрайт выглядел бы некликабельным.
      if (values.visible === 0 && !(current.ghosts && scriptHidden(object, values))) continue;
      const local = transformPoint(invertAffine(objectMatrix(object, values)), point.x, point.y);
      const left = -object.pivot.x * object.width;
      const top = -object.pivot.y * object.height;
      const inherited = inheritedFor?.(object);
      if (object.artMesh) {
        const surface = object;
        const geometry = meshSurfaceGeometry(surface, object.width, object.height, values, stateOffsets(object.id),inherited);
        if (geometry) {
          const bent = geometry;
          const content = { x: local.x - left, y: local.y - top };
          for (let i = 0; i < bent.triangles.length; i += 3) {
            if (pointInPolygon(content, bent.triangles.slice(i, i + 3).map((id) => bent.targets[id]))) return object;
          }
        }
        continue;
      }
      const contentBounds=object.kind==="shape"&&object.shape?shapeContentBounds(object.shape):null;
      if(object.kind==="shape" && !contentBounds) continue;
      const hitLeft=left+(contentBounds?.x??0),hitTop=top+(contentBounds?.y??0);
      if (local.x >= hitLeft && local.x <= hitLeft + (contentBounds?.width??object.width) && local.y >= hitTop && local.y <= hitTop + (contentBounds?.height??object.height)) return object;
    }
    return null;
  };

  /**
   * Экранные рамки всех объектов по базовой позе (без анимационного кадра,
   * иначе выделение прыгало бы от кадра к кадру). Видимость намеренно не
   * учитывается: рамка и лассо выделяют и скрытые объекты.
   */
  const screenBoxes = (): { id: string; box: Box; corners: Point[] }[] => {
    const current = propsRef.current;
    const { zoom, x, y } = camera.current;
    const result: { id: string; box: Box; corners: Point[] }[] = [];
    for (const object of current.preset.objects) {
      const corners = object.kind !== "group"
        ? objectOutline(object, staticValues(object))
        : groupBounds(current.preset, object.id);
      if (!corners?.length) continue;
      const screen = corners.map((point) => ({ x: x + point.x * zoom, y: y + point.y * zoom }));
      result.push({ id: object.id, corners: screen, box: boxFromCorners(screen) });
    }
    return result;
  };

  const finishMarquee = (current: Extract<Interaction, { type: "marquee" }>) => {
    const rect = boxFromPoints(current.start, current.points.at(-1) ?? current.start);
    const tiny = Math.abs(rect.maxX - rect.minX) < 3 && Math.abs(rect.maxY - rect.minY) < 3;
    if (tiny) {
      if (!current.additive) propsRef.current.onSelect(null, "replace");
      return;
    }
    const hits = screenBoxes()
      .filter((entry) => current.shape === "rect"
        ? boxIntersects(entry.box, rect)
        : polygonIntersectsBox(current.points, entry.box))
      .map((entry) => entry.id);
    if (!hits.length) {
      if (!current.additive) propsRef.current.onSelect(null, "replace");
      return;
    }
    propsRef.current.onSelectMany(hits, current.additive ? "add" : "replace");
  };

  /*
   * Настройки сетки живут здесь, а не в параметрах объекта: кисть, симметрия и
   * автосетка — это инструменты, которыми работают на сцене, и держать их
   * галками в инспекторе значит искать ручку не там, где ею машут.
   */
  const meshTarget = props.preset.objects.find((item) => item.id === props.primaryId);
  /**
   * Вклад состояний для объекта — то, что видно на сцене.
   *
   * Ручки сетки и нарезки рисуются и ловятся по **той же** форме, что и картинка:
   * авторская сетка плюс смещения предпросмотра. Иначе записанный ключ гнул бы
   * изображение, а узлы стояли бы на старой форме — и правка выглядела бы
   * потерянной.
   */
  const stateOffsets = (objectId: string): Record<string, Vec2> | undefined => {
    const preview = propsRef.current.preview;
    const object=propsRef.current.preset.objects.find(o=>o.id===objectId);
    return object?.artMesh?artStateOffsets(object,propsRef.current.frameRef.current,preview):undefined;
  };
  useEffect(() => {
    if (props.tool === "pen" && props.preset.objects.find((item) => item.id === props.primaryId)?.kind !== "shape") props.onTool("move");
  }, [props.primaryId, props.tool, props.preset.objects]);

  return (
    <section className="scene-panel panel-surface">
      <div className="scene-toolbar">
        <div className="scene-title"><div><span className="eyebrow">ПРЕВЬЮ</span><h2>Сцена</h2></div><ShortcutGuide /></div>
        <div className="scene-tools">
          <button className={(!edgeTool && (props.tool === "move" || ((props.tool==="deform"||props.tool==="warp"||(props.tool==='transform'&&artPointTarget)) && !artBrush && (chosenPointTool??"move")==="move"))) ? "active" : ""} title={`Выделение и перемещение (${toolKey("move")}) · Ctrl+клик — добавить, Shift+клик — тоже добавить`} onClick={() => {chooseSceneTool("move");}}><MousePointer2 size={15} /></button>
{props.tool==='deform'&&<button className={edgeTool?"active":""} aria-label="Ручные рёбра" aria-pressed={edgeTool} title="Ручные рёбра: соединять вершины по порядку без изменения выделения. Клик мимо вершины завершает цепочку." onClick={()=>{artEdgeAnchor.current=null;setArtEdgeTool(old=>!old);markDirty();}}><svg aria-hidden="true" width="16" height="16" viewBox="0 0 16 16" fill="none"><path d="M4.5 11.5 11.5 4.5" stroke="currentColor" strokeWidth="1.5"/><circle cx="3.5" cy="12.5" r="2" fill="currentColor"/><circle cx="12.5" cy="3.5" r="2" fill="currentColor"/></svg></button>}
           <SceneToolOptions pinnable label="Кисть артмеша" active={artBrush} icon={<Brush size={15}/>} onClick={()=>chooseSceneTool("brush")}>
            <fieldset className="brush-options-section"><legend>Параметры кисти</legend><label>Радиус<input aria-label="Радиус кисти артмеша" type="number" min={1} max={1000} value={artRadius} onChange={e=>setArtRadius(Math.max(1,Math.min(1000,Number(e.target.value)||1)))}/></label>
            <label>Сила<input aria-label="Сила кисти артмеша" type="range" min={0} max={1} step={.01} value={artStrength} onChange={e=>setArtStrength(Number(e.target.value))}/></label>
            <label>Жёсткость<input aria-label="Жёсткость кисти артмеша" type="range" min={0} max={1} step={.01} value={artHardness} onChange={e=>setArtHardness(Number(e.target.value))}/></label>
            <label>Режим<select aria-label="Режим кисти артмеша" value={artDynamic?"dynamic":"static"} onChange={e=>setArtDynamic(e.target.value==="dynamic")}><option value="static">Статичная</option><option value="dynamic">Динамичная</option></select></label></fieldset>
            <fieldset className="brush-options-section"><legend>Влияние нажима</legend><label title="Нажим стилуса временно заменяет ручную силу; мышь использует ручное значение"><input type="checkbox" aria-label="Нажим пера — сила кисти" checked={artPressure} onChange={e=>setArtPressure(e.target.checked)}/>Нажим пера → сила</label>
            <label title="Нажим умножает выбранный радиус"><input type="checkbox" aria-label="Нажим пера — радиус кисти" checked={artPressureRadius} onChange={e=>setArtPressureRadius(e.target.checked)}/>Нажим пера → радиус</label>
            <label title="Нажим временно заменяет ручную жёсткость"><input type="checkbox" aria-label="Нажим пера — жёсткость кисти" checked={artPressureHardness} onChange={e=>setArtPressureHardness(e.target.checked)}/>Нажим пера → жёсткость</label>
            </fieldset><small>Нажмите кнопку кисти ещё раз, чтобы закрыть настройки.</small>
            <output aria-label="Текущий нажим пера">Нажим: {livePointer==='pen'?`${Math.round(livePressure*100)}%`:'нет сигнала пера'} · сила: {Math.round((livePointer==='pen'&&artPressure?pressureResponse(livePressure,artPressureCurve):artStrength)*100)}% · радиус: {(artRadius*(livePointer==='pen'&&artPressureRadius?pressureResponse(livePressure,artPressureCurve):1)).toFixed(1)} · жёсткость: {Math.round(100*(livePointer==='pen'&&artPressureHardness?pressureResponse(livePressure,artPressureCurve):artHardness))}%</output>
            <PressureTester curve={artPressureCurve}/><PressureCurveEditor pressure={livePressure} value={artPressureCurve} onChange={setArtPressureCurve} disabled={!artPressure&&!artPressureRadius&&!artPressureHardness}/>
           </SceneToolOptions>
           <SceneToolOptions label="Симметрия артмеша" active={artSymmetry} icon={<FlipHorizontal2 size={15}/>} onClick={()=>setArtSymmetry(v=>!v)}>
            <label>Привязка оси<select aria-label="Привязка оси симметрии" value={artAxes[props.primaryId??'']?.mode??'center'} onChange={e=>{const id=props.primaryId;if(id)setArtAxes(old=>({...old,[id]:{mode:e.target.value as 'center'|'pivot'|'manual',point:meshTarget?axisCenter(meshTarget):{x:0,y:0}}}));}}><option value="center">Центр спрайта</option><option value="pivot">Пивот</option><option value="manual">Вручную</option></select></label>
            <small>Центральная ручка — положение, крайняя — поворот. ПКМ по оси — зеркальная копия выделения.</small>
            <label>Угол оси, °<input aria-label="Угол симметрии артмеша" type="number" value={artSymmetryAngle} onChange={e=>setArtSymmetryAngle(Number(e.target.value)||0)}/></label>
           </SceneToolOptions>
          <button className={(props.tool === "marquee" || ((props.tool==="deform"||props.tool==="warp"||(props.tool==='transform'&&artPointTarget)) && !artBrush && (chosenPointTool??"move")==="marquee")) ? "active" : ""} title={`Выделение рамкой (${toolKey("marquee")}) · Shift — добавить к выборке`} onClick={() => {chooseSceneTool("marquee");}}><BoxSelect size={15} /></button>
          <button className={(props.tool === "lasso" || ((props.tool==="deform"||props.tool==="warp"||(props.tool==='transform'&&artPointTarget)) && !artBrush && (chosenPointTool??"move")==="lasso")) ? "active" : ""} title={`Выделение лассо (${toolKey("lasso")}) · Shift — добавить к выборке`} onClick={() => {chooseSceneTool("lasso");}}><LassoSelect size={15} /></button>
          <button className={props.tool === "pivot" ? "active" : ""} title={`Пивот (${toolKey("pivot")})`} onClick={() => chooseSceneTool("pivot")}><Crosshair size={15} /></button>
          {props.preset.objects.find((item) => item.id === props.primaryId)?.kind === "shape" && <button
            className={props.tool === "pen" ? "active" : ""}
            title={`Перо (${toolKey("pen")}) · клик ставит точку между ближайшими, Alt+клик меняет сглаживание точки`}
            onClick={() => chooseSceneTool("pen")}
          ><PenTool size={15} /></button>}
          <button className={props.tool === "pan" ? "active" : ""} title="Панорамирование (Space)" onClick={() => chooseSceneTool("pan")}><Hand size={15} /></button>
          {/* Деформация — отдельной группой: зона и углы это разные правки,
              и в работе они не должны пересекаться. */}
          <span className="tool-separator" />
          {props.tool==='transform'&&<button aria-label="Цель трансформации" title="Переключить объект / точки артмеша" onClick={()=>setArtPointTarget(v=>!v)}>{artPointTarget?'Точки':'Объект'}</button>}
          <button className={props.tool==="transform"?"active":""} title={`Базовый трансформ (${toolKey("transform")}) · Ctrl — рамка · Alt — пивот · Shift — пропорции / центр`} onClick={()=>chooseSceneTool("transform")}><Scan size={15}/></button>
          <button
            className={props.tool === "warp" ? "active" : ""}
            title={`Деформация артмеша (${toolKey("warp")})`}
            disabled={!props.primaryId}
            onClick={() => chooseSceneTool("warp")}
          ><Frame size={15} /></button>
          <button
            className={props.tool === "deform" ? "active" : ""}
            title={`Правка базы и топологии артмеша (${toolKey("deform")})`}
            disabled={!props.primaryId}
            onClick={() => chooseSceneTool("deform")}
          ><Move3D size={15} /></button>
          {(props.tool==="warp"||props.tool==="deform")&&meshTarget&&<button className={artPanelOpen?"active":""} aria-label="Панель артмеша" title="Панель артмеша" aria-expanded={artPanelOpen} onClick={()=>setArtPanelOpen(v=>!v)}><SlidersHorizontal size={16}/></button>}
          <span className="tool-separator" />
          <button className={props.showGrid ? "active" : ""} title={`Сетка: ${props.showGrid ? "вкл" : "выкл"}`} onClick={props.onToggleGrid}><Grid3X3 size={15} /></button>
          <button
            className={props.ghostPref ? "active" : ""}
            title={`Отображать скрытые слои в паузе и стопе: ${props.ghostPref ? "вкл" : "выкл"}`
              + (props.ghosts ? " · Alt+клик по призраку возвращает объект в кадр" : "")}
            onClick={props.onToggleGhosts}
          >
            <Ghost size={15} />
          </button>
          <button
            className={props.bounds !== "off" ? "active" : ""}
            title={`Границы спрайтов и групп: ${GUIDE_LABEL[props.bounds]}`}
            onClick={props.onCycleBounds}
          >
            <Scan size={15} />
            {props.bounds !== "off" && <span className="tool-state">{props.bounds === "all" ? "все" : "выд."}</span>}
          </button>
          <button
            className={props.pivots !== "off" ? "active" : ""}
            title={`Пивоты: ${GUIDE_LABEL[props.pivots]}`}
            onClick={props.onCyclePivots}
          >
            <CircleDot size={15} />
            {props.pivots !== "off" && <span className="tool-state">{props.pivots === "all" ? "все" : "выд."}</span>}
          </button>
          <span className="tool-separator" />
          <button title="Вписать сцену" onClick={fit}><Focus size={15} /></button>
        </div>
      </div>
      {artPanelOpen&&(props.tool==="warp"||props.tool==="deform")&&meshTarget&&["sprite","media","shape","group"].includes(meshTarget.kind??"sprite")&&<ArtMeshToolsPanel onClose={()=>setArtPanelOpen(false)} tools={<>
{props.tool==="deform"&&<label className="artmesh-check"><input type="checkbox" checked={artReference} onChange={e=>setArtReference(e.target.checked)}/>Показывать исходник для обводки</label>}

            {meshTarget.artMesh&&<>

              <button onClick={()=>{artEdgeAnchor.current=null;artSelection.current={objectId:meshTarget.id,ids:selectionCount?new Set():new Set(meshTarget.artMesh!.vertices.map(v=>v.id))};markDirty();}}>{selectionCount?'Снять выделение':'Выделить всё'}</button>
              {props.tool==="deform"&&<button title="Без выделения — восстановить автолинии всех точек. С выделением — соединить выбранные точки между собой и с окружением, восстанавливая затронутые вырезы. Ручные рёбра сохраняют приоритет." onClick={()=>{
                const selection=artSelection.current;
                const ids=selection.objectId===meshTarget.id?meshTarget.artMesh!.vertices.filter(v=>selection.ids.has(v.id)).map(v=>v.id):[];
                const command:ArtTopologyCommand={type:"autoEdges",ids};
                try{editArtTopology(meshTarget,command);commitArtTopology(meshTarget.id,command);setArtTopologyError("");artEdgeAnchor.current=null;markDirty();}
                catch(error){setArtTopologyError(error instanceof Error?error.message:"Не удалось создать автолинии.");}
              }}>Создать автолинии</button>}
              {props.tool==="deform"&&<button title="Удалить выбранные вершины и прилегающие грани; образуются отверстия" onClick={()=>{
                const selection=artSelection.current;
                if(selection.objectId!==meshTarget.id||!selection.ids.size)return;
                commitArtTopology(meshTarget.id,{type:"remove",rebuild:true,ids:[...selection.ids]});selection.ids.clear();markDirty();
              }}>Удалить вершины</button>}

            </>}
</>} mesh={<><button title="Сгенерировать артмеш" aria-label="Сгенерировать артмеш" onClick={()=>setArtGenerator("single")}><Grid3X3 size={15}/>Генератор…</button>
            <ArtMeshDropdown label="Копировать"><button aria-label="Копировать артмеш" disabled={!meshTarget.artMesh} title="Копировать всю сетку и авторскую деформацию в общий буфер" onClick={()=>{
              try{holdArtMesh(meshTarget);setArtTopologyError("");}catch(error){setArtTopologyError(error instanceof Error?error.message:"Ошибка копирования.");}
            }}>Все точки</button>

            <button aria-label="Копировать точки" title="Копировать только выделенные точки, их внутренние связи и деформацию в общий буфер" onClick={()=>{if(artSelection.current.objectId===meshTarget.id&&artSelection.current.ids.size)holdArtSelection(meshTarget,artSelection.current.ids);}}>Выделенные точки</button></ArtMeshDropdown>
            <ArtMeshDropdown label="Вставить">            <button title="Вставлять точки из общего буфера: ЛКМ — копия, ПКМ/Esc — завершить" aria-label="Вставить точки" onClick={()=>{if(props.tool!=='deform')chooseSceneTool('deform');startFloatingPaste();}}>Добавить</button>
            <button aria-label="Вставить артмеш…" title="Вставить новый артмеш с подтверждением замены" onClick={()=>{
              const clip=heldArtMesh();if(clip)setArtPaste(clip);else setArtTopologyError("Буфер артмеша пуст.");
            }}>Заменить</button></ArtMeshDropdown>
</>}/>}
      {artContext&&<div className="artmesh-context" role="menu" style={{position:'fixed',left:artContext.x,top:artContext.y}}><button role="menuitem" onClick={()=>{const object=propsRef.current.preset.objects.find(o=>o.id===propsRef.current.primaryId);if(object?.artMesh&&artSelection.current.ids.size){holdArtSelection(object,artSelection.current.ids);const clip=heldArtMesh()!;commitArtTopology(object.id,{type:'paste',clip,at:artClipCenter(clip),mirror:{angle:artToolRef.current.angle,center:axisCenter(object)}});}setArtContext(null);}}>Зеркально скопировать выделенное</button><button role="menuitem" onClick={()=>setArtContext(null)}>Закрыть</button></div>}
      {artPaste&&meshTarget&&<ArtMeshPasteDialog object={meshTarget} clip={artPaste} onClose={()=>setArtPaste(null)} onApply={(scale,pose)=>{
        props.onArtPaste(meshTarget.id,artPaste,scale,pose);setArtPaste(null);artSelection.current={objectId:meshTarget.id,ids:new Set()};
      }}/>}
      {artGenerator&&meshTarget&&<ArtMeshGenerator key={`${meshTarget.id}-${artGenerator}`}
        object={meshTarget} captureAlpha={object=>captureArtAlpha(object,object.kind==="media"?(mediaAssets.current.video(object.id)??mediaAssets.current.image(object.id)):assets.current.get(object.image))}
        batch={{root:meshTarget.id,objects:props.preset.objects,onApply:(meshes,inherit)=>{props.onArtBatch(meshes,inherit);setArtGenerator(false);}}} width={meshTarget.width} height={meshTarget.height} nextId={meshTarget.artMesh?.nextId??0}
        onClose={()=>setArtGenerator(false)} onApply={(mesh,dimensions)=>{props.onArtMesh(meshTarget.id,mesh,{},true,dimensions);setArtGenerator(false);if(props.tool!=="deform")chooseSceneTool("deform");}}/>}
      <div className="scene-workarea">
      <div
        className={`scene-viewport tool-${props.tool}`}
        ref={viewport}
        data-scene="viewport"
        onDragOver={(event) => {
          if (!propsRef.current.onDropFiles || !Array.from(event.dataTransfer.types).includes("Files")) return;
          event.preventDefault();
          event.dataTransfer.dropEffect = "copy";
        }}
        onDrop={(event) => {
          const drop = propsRef.current.onDropFiles;
          if (!drop || !event.dataTransfer.files.length) return;
          event.preventDefault();
          drop(event.dataTransfer.files);
        }}
      >
        {artTopologyError&&<div className="scene-topology-warning" role="status"><span>{artTopologyError}</span><button aria-label="Закрыть предупреждение" onClick={()=>setArtTopologyError("")}>×</button></div>}
          <canvas
          ref={canvas}
          tabIndex={0}
          onPointerDown={(event) => {
            if (event.button !== 0 && event.button !== 1) return;
            event.currentTarget.focus({preventScroll:true});
            event.currentTarget.setPointerCapture(event.pointerId);
            const current = propsRef.current;
            const pan = current.tool === "pan" || event.button === 1 || spaceDown.current;
            if (pan) {
              const point = screenPoint(event);
              interaction.current = { type: "pan", startX: point.x, startY: point.y, camera: { ...camera.current } };
              return;
            }
            // Инструмент пера, но контур не выбран: клик не должен выделять
            // чужие объекты, иначе перо «переключает фокус» вместо рисования.
            if (current.tool === "pen" && !current.pen && !artBrush) return;
            const point = scenePoint(event);
            if(artBrush){const raw=brushPressure(event,true);updatePressure(raw,event.pointerType==='pen'&&artPressure?pressureResponse(raw,artPressureCurve):artStrength,point,pressureResponse(raw,artPressureCurve),event.pointerType);hover.current=point;markDirty();}
            const selectedObject=current.preset.objects.find(o=>o.id===current.primaryId);
            if(floatingPaste.current&&selectedObject){const paste=floatingPaste.current;if(paste.objectId===selectedObject.id){const matrix=objectMatrix(selectedObject,liveFrame(current.preset)?.objects[selectedObject.id]??staticValues(selectedObject));paste.at=artEditorPoint(selectedObject,point,matrix);const before=new Set(selectedObject.artMesh?.vertices.map(v=>v.id)??[]),command:ArtTopologyCommand={type:'paste',clip:paste.clip,at:paste.at,...(artSymmetry?{symmetry:{angle:artSymmetryAngle,center:axisCenter(selectedObject)}}:{})};commitArtTopology(selectedObject.id,command);const next=editArtTopology(selectedObject,command);artSelection.current={objectId:selectedObject.id,ids:new Set(next.artMesh!.vertices.filter(v=>!before.has(v.id)).map(v=>v.id))};markDirty();return;}}
            if(selectedObject&&artToolRef.current.symmetry){const matrix=objectMatrix(selectedObject,liveFrame(current.preset)?.objects[selectedObject.id]??staticValues(selectedObject)),local=artEditorPoint(selectedObject,point,matrix),center=axisCenter(selectedObject),a=artToolRef.current.angle*Math.PI/180;
              const world=(p:Vec2)=>transformPoint(matrix,p.x-selectedObject.pivot.x*selectedObject.width,p.y-selectedObject.pivot.y*selectedObject.height);
              const c=world(center),t=world({x:center.x-Math.sin(a)*60,y:center.y+Math.cos(a)*60});
              const rotate=Math.hypot(t.x-point.x,t.y-point.y)<8/camera.current.zoom;
              if(rotate||Math.hypot(c.x-point.x,c.y-point.y)<8/camera.current.zoom){axisDrag.current={object:selectedObject,matrix,center,rotate};setArtContext(null);return;}
            }
            if(!edgeTool&&selectedObject?.artMesh&&pointFrame.current&&(current.tool==='deform'||current.tool==='warp'||(current.tool==='transform'&&artPointTarget))&&!artBrush&&artPickMode==='move'&&!event.ctrlKey&&!event.metaKey&&!event.shiftKey&&!event.altKey){
              const f=pointFrame.current,handle=hitPointFrame(f.bounds,point,camera.current.zoom,f.pivot);
              if(handle){const frame=liveFrame(current.preset),matrix=objectMatrix(selectedObject,frame?.objects[selectedObject.id]??staticValues(selectedObject)),points=artFramePoints(current.preset,frame,undefined,current.preview),deform=createParentMeshTransforms(current.preset,frame,points)?.(selectedObject),rest=current.tool==='deform',pose=addArtOffsets(selectedObject.artPose,points.get(selectedObject.id));
                const vertices=selectedObject.artMesh.vertices.filter(v=>artSelection.current.ids.has(v.id)).map(v=>{const local=rest?v.rest:artPosition(v,pose),q=deform?deform(local):local;return {id:v.id,local,world:transformPoint(matrix,q.x-selectedObject.pivot.x*selectedObject.width,q.y-selectedObject.pivot.y*selectedObject.height)};});
                groupDrag.current={object:selectedObject,matrix,mode:rest?'rest':'pose',handle,start:point,bounds:f.bounds,pivot:f.pivot,vertices,deform,symmetry:artSymmetry?{axis:artSymmetryAngle,pairs:artSymmetryPairs(selectedObject.artMesh,{angle:artSymmetryAngle,center:axisCenter(selectedObject)})}:undefined};
                if(handle!=='pivot')current.onDragStart();return;
              }
            }
            if(current.tool==="transform"&&!artPointTarget){
              const object=current.preset.objects.find(o=>o.id===current.primaryId);
              if(object){const frame=liveFrame(current.preset),values=frame?.objects[object.id]??staticValues(object),zone=worldZone(object,values),handle=hitTransform(zone,point,camera.current.zoom);
                if(handle){current.onDragStart();transformDrag.current={object,values,zone,handle,start:point,ctrl:event.ctrlKey||event.metaKey};return;}}
            }
            const pointObject=current.preset.objects.find(o=>o.id===current.primaryId);
            const shapeItem=artBrush&&pointObject?.shape&&(current.tool==="pen"||!pointObject.artMesh)?pointObject.shape.items.find(item=>item.points.length>0&&(!current.pen||current.pen.objectId!==pointObject.id||item.id===current.pen.itemId)):undefined;
            const shapeBrush=shapeItem?{itemId:shapeItem.id,smoothing:shapeItem.points.map((_,i)=>smoothingOf(shapeItem,i))}:undefined;
            const artObject=pointObject&&shapeItem?{...pointObject,artPose:{},artMesh:{schema:1 as const,nextId:shapeItem.points.length,vertices:shapeItem.points.map((rest,i)=>({id:`v${i}`,rest,uv:{x:rest.x/pointObject.width,y:rest.y/pointObject.height}})),triangles:[] as [string,string,string][]}}:pointObject;
            if(!edgeTool&&artObject&&!artObject.artMesh&&current.tool==="deform"&&!artBrush&&!event.altKey&&!event.ctrlKey&&!event.metaKey){
              const frame=liveFrame(current.preset),matrix=objectMatrix(artObject,frame?.objects[artObject.id]??staticValues(artObject));
              try{commitArtTopology(artObject.id,{type:"create",point:artEditorPoint(artObject,point,matrix),connect:true});setArtTopologyError("");}catch(error){setArtTopologyError(error instanceof Error?error.message:"Не удалось создать точку.");}markDirty();return;
            }
            if(artObject?.artMesh&&(current.tool==="warp"||current.tool==="deform"||(current.tool==="transform"&&artPointTarget)||artBrush)){
              hover.current=point;
              const frame=liveFrame(current.preset);
              const values=frame?.objects[artObject.id]??staticValues(artObject);
              const points=artFramePoints(current.preset,frame,undefined,current.preview);
              const deform=shapeBrush?undefined:createParentMeshTransforms(current.preset,frame,points)?.(artObject);
              const pose=addArtOffsets(artObject.artPose,points.get(artObject.id));
              const matrix=objectMatrix(artObject,values),rest=current.tool==="deform"||!!shapeBrush;
              let nearest:string|null=null,distance=10/camera.current.zoom;
              const pointerLocal=artEditorPoint(artObject,point,matrix);
              const center=axisCenter(artObject);
              const reflected=reflectArtVector({x:pointerLocal.x-center.x,y:pointerLocal.y-center.y},artSymmetryAngle);
              const reflectedLocal={x:reflected.x+center.x,y:reflected.y+center.y};
              const reflectedWorld=transformPoint(matrix,reflectedLocal.x-artObject.pivot.x*artObject.width,reflectedLocal.y-artObject.pivot.y*artObject.height);
              const candidates=artObject.artMesh.vertices.map(v=>{
                const source=rest?v.rest:artPosition(v,pose),p=deform?deform(source):source;
                const world=transformPoint(matrix,p.x-artObject.pivot.x*artObject.width,p.y-artObject.pivot.y*artObject.height);
                const d=Math.hypot(world.x-point.x,world.y-point.y);
                if(d<distance){distance=d;nearest=v.id;}
                const mirroredDistance=artSymmetry?Math.hypot(world.x-reflectedWorld.x,world.y-reflectedWorld.y):Infinity;
                return {id:v.id,world,start:source,seed:source,mirrored:mirroredDistance<d,distance:Math.min(d,mirroredDistance),weight:artBrushWeight(Math.min(d,mirroredDistance),artRadius,artHardness)};
              });
              if(artSelection.current.objectId!==artObject.id)artSelection.current={objectId:artObject.id,ids:new Set()};
              const selected=artSelection.current.ids;
              if((!edgeTool&&!(event.ctrlKey||event.metaKey))||event.altKey)artEdgeAnchor.current=null;
              if(rest&&!artBrush&&edgeTool&&!event.altKey){
                if(!nearest){artEdgeAnchor.current=null;edgeHighlights.current=[];markDirty();return;}
                const anchor=artEdgeAnchor.current;
                try{
                  if(anchor?.objectId===artObject.id&&anchor.id!==nearest&&artObject.artMesh.vertices.some(v=>v.id===anchor.id)){
                    const command:ArtTopologyCommand={type:"addEdges",ids:[anchor.id,nearest]};
                    editArtTopology(artObject,command); // Validate before committing/history.
                    commitArtTopology(artObject.id,command);
                  }
                  edgeHighlights.current=anchor?[anchor.id,nearest]:[nearest];artEdgeAnchor.current=anchor&&!(event.ctrlKey||event.metaKey)?null:{objectId:artObject.id,id:nearest};setArtTopologyError("");
                }catch(error){setArtTopologyError(error instanceof Error?error.message:"Не удалось создать ручное ребро.");}
                markDirty();return;
              }
              if(edgeTool&&!event.altKey){markDirty();return;}
              if(rest&&!artBrush&&event.altKey&&artPickMode==="move"){
                const cursor=artEditorPoint(artObject,point,matrix);
                const local=inverseArtEditorPoint(cursor,candidates.find(v=>v.id===nearest)?.start??cursor,deform);
                try{
                  if(nearest){commitArtTopology(artObject.id,{type:"remove",rebuild:true,ids:[nearest]});selected.delete(nearest);}
                  else if(local){
                    const byId=new Map(candidates.map(v=>[v.id,v.world]));
                    let edge:string[]|undefined,edgeDistance=6/camera.current.zoom;
                    const edgeCandidates=[...artObject.artMesh.triangles.flatMap(face=>face.map((id,i)=>[id,face[(i+1)%3]])),...artObject.artMesh.manualEdges??[]];
                    for(const pair of edgeCandidates){
                      const a=byId.get(pair[0])!,b=byId.get(pair[1])!,dx=b.x-a.x,dy=b.y-a.y,length=dx*dx+dy*dy;
                      if(!length)continue;
                      const t=Math.max(0,Math.min(1,((point.x-a.x)*dx+(point.y-a.y)*dy)/length));
                      const d=Math.hypot(point.x-a.x-t*dx,point.y-a.y-t*dy);
                      if(d<edgeDistance){edgeDistance=d;edge=[pair[0],pair[1]];}
                    }
                    if(edge)commitArtTopology(artObject.id,{type:"removeEdge",rebuild:true,ids:edge});
                    else{const face=bindArtPoint(artObject.artMesh,local);if(face)commitArtTopology(artObject.id,{type:"removeFace",rebuild:true,ids:face.ids});}
                  }
                  setArtTopologyError("");
                }catch(error){setArtTopologyError(error instanceof Error?error.message:"Не удалось удалить элемент.");}
                markDirty();return;
              }
              if(artPickMode!=="move"){
                artArea.current={objectId:artObject.id,shape:artPickMode,path:[point],points:candidates,previous:new Set(selected),mode:event.altKey?"subtract":event.shiftKey?"add":"replace"};
                markDirty();return;
              }
              if(!artBrush&&event.shiftKey){
                if(nearest){if(selected.has(nearest))selected.delete(nearest);else selected.add(nearest);}
                if(rest&&selected.size===3){try{addArtFace({...artObject.artMesh,triangles:artObject.artMesh.manualFaces??[]},[...selected]);commitArtTopology(artObject.id,{type:"addFace",ids:[...selected]});setArtTopologyError("");}catch(error){setArtTopologyError(error instanceof Error?error.message:"Не удалось закрепить грань.");}}
                markDirty();return;
              }
              if(!artBrush&&nearest&&!selected.has(nearest)){selected.clear();selected.add(nearest);}
              if(!artBrush&&!nearest){
                selected.clear();
                if(rest){
                  const cursor=artEditorPoint(artObject,point,matrix),seed=candidates.reduce<typeof candidates[number]|undefined>((best,v)=>!best||Math.hypot(v.world.x-point.x,v.world.y-point.y)<Math.hypot(best.world.x-point.x,best.world.y-point.y)?v:best,undefined);
                  const local=inverseArtEditorPoint(cursor,seed?.start??cursor,deform);
                  if(local)try{commitArtTopology(artObject.id,{type:"create",point:local,connect:true});setArtTopologyError("");}catch(error){setArtTopologyError(error instanceof Error?error.message:"Не удалось создать точку.");}
                }
                markDirty();return;
              }
              const vertices=candidates.filter(v=>artBrush?(artDynamic||artPressureRadius||artPressureHardness||v.weight>0):selected.has(v.id)).map(v=>({...v,weight:artBrush?v.weight:1}));
              if(vertices.length){
                const symmetry=!artSymmetry?undefined:{axis:artSymmetryAngle,pairs:artSymmetryPairs(artObject.artMesh,{angle:artSymmetryAngle,center:axisCenter(artObject)})};
                if(!shapeBrush)current.onDragStart();artDrag.current={shape:shapeBrush,object:artObject,matrix,mode:rest?"rest":"pose",deform,vertices,cursor:artEditorPoint(artObject,point,matrix),symmetry:symmetry,brush:artBrush?{pressure:artPressure,pressureRadius:artPressureRadius,pressureHardness:artPressureHardness,curve:artPressureCurve,travel:{x:0,y:0},dynamic:artDynamic,radius:artRadius,hardness:artHardness,strength:artStrength,center:axisCenter(artObject),angle:artSymmetry?artSymmetryAngle:undefined,last:point,deltas:{}}:undefined};markDirty();}
              return;
            }
            if(current.tool==="warp"||current.tool==="deform"||(current.tool==="transform"&&artPointTarget)||artBrush)return;
            if (current.pen) {
              const object = current.preset.objects.find((item) => item.id === current.pen!.objectId);
              const item = object?.shape?.items.find((entry) => entry.id === current.pen!.itemId);
              if (object && item) {
                const local = shapePoint(object, current.frameRef.current, point);
                const action = penAction(item, local, 12 / camera.current.zoom, event.altKey);
                if (action.type === "toggle-smoothing") {
                  current.onPenSmoothing?.(object.id, item.id, action.index, action.value);
                  return;
                }
                // Клик по первой точке замыкает контур — так перо и должно
                // работать, иначе «замкнуть» можно только галочкой во вкладке.
                if (action.type === "close") {
                  current.onPenClosed?.(object.id, item.id, true);
                  return;
                }
                if (action.type === "drag") {
                  interaction.current = { type: "pen", objectId: object.id, itemId: item.id, index: action.index };
                  return;
                }
                // Новая точка встаёт между двумя ближайшими, а не в конец: так
                // контур не «перескакивает» через всю фигуру.
                const points = [...item.points];
                points.splice(action.index, 0, { x: roundPoint(local.x), y: roundPoint(local.y) });
                const smoothing = item.points.map((_, index) => smoothingOf(item, index));
                smoothing.splice(action.index, 0, action.smoothing);
                current.onPenPoints?.(object.id, item.id, points, smoothing);
                interaction.current = { type: "pen", objectId: object.id, itemId: item.id, index: action.index };
                return;
              }
            }
            if (current.tool === "pivot" && current.primaryId) {
              const object = current.preset.objects.find((item) => item.id === current.primaryId);
              // Пивот объекта — это его база: точка переезжает под курсор, а
              // картинка остаётся на месте (смещение базы компенсирует сдвиг
              // пивота), дети спрайта и группы тоже не дёргаются.
              if (object) {
                const values = liveFrame(current.preset)?.objects[object.id] || staticValues(object);
                const pivot = object.kind !== "group"
                  ? (() => {
                    const local = transformPoint(invertAffine(objectMatrix(object, values)), point.x, point.y);
                    return {
                      x: (local.x + object.pivot.x * object.width) / object.width,
                      y: (local.y + object.pivot.y * object.height) / object.height,
                    };
                  })()
                  : (() => {
                    // У группы картинки нет, её «картинка» — дети. В pivot
                    // пишется UV точки в габаритах группы — по нему физика
                    // понимает «тяжёлую» сторону.
                    const bounds = groupBounds(current.preset, object.id);
                    if (!bounds) return object.pivot;
                    const xs = bounds.map((corner) => corner.x);
                    const ys = bounds.map((corner) => corner.y);
                    const width = Math.max(...xs) - Math.min(...xs);
                    const height = Math.max(...ys) - Math.min(...ys);
                    const unit = (value: number) => Math.min(1, Math.max(0, value));
                    return {
                      x: width > 0 ? unit((point.x - Math.min(...xs)) / width) : object.pivot.x,
                      y: height > 0 ? unit((point.y - Math.min(...ys)) / height) : object.pivot.y,
                    };
                  })();
                current.onPivot(object.id, { x: point.x, y: point.y }, pivot);
                return;
              }
            }
            if (current.tool === "marquee" || current.tool === "lasso") {
              const screen = screenPoint(event);
              const shape = current.tool === "lasso" ? "lasso" : "rect";
              interaction.current = {
                type: "marquee",
                shape,
                start: screen,
                points: [screen],
                additive: event.shiftKey || event.ctrlKey || event.metaKey,
              };
              marqueeRef.current = { shape, start: screen, current: screen, points: [screen] };
              markDirty();
              return;
            }
            const hit = hitTest(point);
            // Alt+клик по призраку возвращает объект в кадр или прячет его
            // снова. Скрипт не переписывается: гасится только `enabled` —
            // ровно как глаз в дереве.
            if (hit && event.altKey && current.onToggleGhost) {
              const values = current.frameRef.current?.objects[hit.id] || staticValues(hit);
              if (values.visible === 0 && scriptHidden(hit, values)) {
                current.onToggleGhost(hit.id);
                return;
              }
            }
            // Группа своих пикселей не имеет, но её габарит — такой же хитбокс:
            // пустое место внутри группы хватает саму группу, а не объект за ней.
            const container = hit?.kind === "shape" && hit.id === current.primaryId ? null : containerAt(point, hit);
            const targetObject = container
              ? current.preset.objects.find((object) => object.id === container) ?? hit
              : hit;
            if (!targetObject) {
              if (!event.shiftKey && !event.ctrlKey && !event.metaKey) current.onSelect(null, "replace");
              return;
            }
            if (event.ctrlKey || event.metaKey) { current.onSelect(targetObject.id, "toggle"); return; }
            if (event.shiftKey) { current.onSelect(targetObject.id, "add"); return; }
            // Выделение в структуре важнее того, кто оказался сверху: если точка
            // попала в выделенный объект (или его потомка), тащим выборку, а
            // верхний объект выбирается только кликом без перетаскивания.
            const inSelection = (object: RigObject) => isSelectedTree(current.preset, object.id, current.selectedIds);
            const inside = inSelection(targetObject);
            // Нажатие внутрь выделения (в том числе в габарит выделенной
            // группы) тянет всю выборку. Группа-контейнер, которая не в
            // выделении, тянется сама и никому не уступает: иначе её пустой
            // габарит хватал бы объект за ней.
            const under = inside ? targetObject : (container ? null : hitTest(point, inSelection));
            const initial = Object.fromEntries(current.preset.objects.map((object) => [object.id, { ...object.base }]));
            if (under) {
              current.onDragStart();
              interaction.current = {
                type: "drag",
                ids: selectionRoots(current.preset.objects, current.selectedIds),
                start: point,
                initial,
                pending: inside ? null : targetObject.id,
                moved: false,
              };
              return;
            }
            // Клик по пустому месту габарита группы меняет выбор на саму группу,
            // и она же тянется — «объект за ней» больше не перехватывает жест.
            current.onSelect(targetObject.id, "replace");
            current.onDragStart();
            interaction.current = { type: "drag", ids: [targetObject.id], start: point, initial, pending: null, moved: false };
          }}
          onPointerMove={(event) => {
            if(artBrush&&(event.pointerType==='pen'||pressureDisplay.current.pointerType!==event.pointerType||pressureDisplay.current.raw!==1)){const raw=brushPressure(event,true),point=scenePoint(event);updatePressure(raw,event.pointerType==='pen'&&artPressure?pressureResponse(raw,artPressureCurve):artStrength,point,pressureResponse(raw,artPressureCurve),event.pointerType);hover.current=point;markDirty();}
            if(groupDrag.current){const d=groupDrag.current,end=scenePoint(event);
              if(d.handle==='pivot'){if(pointFrame.current)pointPivot.current={signature:pointFrame.current.signature,point:end};markDirty();return;}
              const deltas:ArtOffsets={};for(const v of d.vertices){const target=transformArtPoint(v.world,d.start,end,d.bounds,d.handle,d.pivot,event.shiftKey),shown=artEditorPoint(d.object,target,d.matrix),local=inverseArtEditorPoint(shown,v.local,d.deform);if(local)deltas[v.id]={x:local.x-v.local.x,y:local.y-v.local.y};}
              if(d.handle==='move'&&pointPivot.current)pointPivot.current={...pointPivot.current,point:{x:d.pivot.x+end.x-d.start.x,y:d.pivot.y+end.y-d.start.y}};
              const final=d.symmetry?mirrorArtDeltas(deltas,d.symmetry.pairs,d.symmetry.axis):deltas,next=editArtVertices(d.object.artMesh!,d.object.artPose??{},final,d.mode,{width:d.object.width,height:d.object.height});
              try{propsRef.current.onArtMesh(d.object.id,d.mode==='rest'?rebuildArtTriangles(next.mesh):next.mesh,next.pose);}catch(error){setArtTopologyError(error instanceof Error?error.message:'Не удалось преобразовать точки.');}markDirty();return;
            }
            if(axisDrag.current){const drag=axisDrag.current,p=artEditorPoint(drag.object,scenePoint(event),drag.matrix);if(drag.rotate)setArtSymmetryAngle(Math.atan2(-(p.x-drag.center.x),p.y-drag.center.y)*180/Math.PI);else setArtAxes(old=>({...old,[drag.object.id]:{mode:'manual',point:p}}));markDirty();return;}
            if(floatingPaste.current&&interaction.current?.type!=='pan'){const paste=floatingPaste.current,object=propsRef.current.preset.objects.find(o=>o.id===paste.objectId);if(object){const matrix=objectMatrix(object,liveFrame(propsRef.current.preset)?.objects[object.id]??staticValues(object));paste.at=artEditorPoint(object,scenePoint(event),matrix);markDirty();return;}}
            if(transformDrag.current){const drag=transformDrag.current,result=transformGesture(drag.object,drag.values,drag.zone,drag.handle,drag.start,scenePoint(event),{ctrl:drag.ctrl,alt:event.altKey,shift:event.shiftKey});propsRef.current.onTransform(drag.object.id,result.base,result.frame);markDirty();return;}
            const area=artArea.current;
            if(area){
              const point=scenePoint(event),last=area.path[area.path.length-1];
              if(area.shape==="rect")area.path=[area.path[0],point];
              else if(Math.hypot(last.x-point.x,last.y-point.y)>2/camera.current.zoom&&area.path.length<4096)area.path.push(point);
              markDirty();return;
            }
            const drag=artDrag.current;
            if(drag){
              const cursor=artEditorPoint(drag.object,scenePoint(event),drag.matrix);
              const deltas:ArtOffsets={};
              const brush=drag.brush;
              const values=brush?pressureBrushValues(event,brush.curve,brush,{strength:brush.pressure,radius:brush.pressureRadius,hardness:brush.pressureHardness}):{strength:1,radius:0,hardness:0};
              const pressure=values.strength;
              if(brush?.dynamic){
                const world=scenePoint(event),last=artEditorPoint(drag.object,brush.last,drag.matrix);
                // Drag returns before the idle hover handler. Keep the displayed
                // footprint at the same center used for dynamic influence,
                // even if no vertices move (zero pressure / empty region).
                hover.current=world;markDirty();
                const step={x:cursor.x-last.x,y:cursor.y-last.y};
                const center=brush.center;
                const reflect=reflectArtVector({x:cursor.x-center.x,y:cursor.y-center.y},brush.angle??0);
                const mirror=transformPoint(drag.matrix,reflect.x+center.x-drag.object.pivot.x*drag.object.width,reflect.y+center.y-drag.object.pivot.y*drag.object.height);
                for(const vertex of drag.vertices){
                  const before=brush.deltas[vertex.id]??{x:0,y:0},source={x:vertex.start.x+before.x,y:vertex.start.y+before.y},shown=drag.deform?drag.deform(source):source;
                  const p=transformPoint(drag.matrix,shown.x-drag.object.pivot.x*drag.object.width,shown.y-drag.object.pivot.y*drag.object.height);
                  const a=Math.hypot(p.x-world.x,p.y-world.y),b=brush.angle===undefined?Infinity:Math.hypot(p.x-mirror.x,p.y-mirror.y);
                  const weight=artBrushWeight(Math.min(a,b),values.radius,values.hardness)*pressure,movement=b<a?reflectArtVector(step,brush.angle!):step;
                  const target={x:shown.x+movement.x*weight,y:shown.y+movement.y*weight},local=inverseArtEditorPoint(target,source,drag.deform);
                  if(local)brush.deltas[vertex.id]={x:local.x-vertex.start.x,y:local.y-vertex.start.y};
                }
                brush.last=world;
                const next=editArtVertices(drag.object.artMesh!,drag.object.artPose??{},drag.symmetry?mirrorArtDeltas(brush.deltas,drag.symmetry.pairs,drag.symmetry.axis):brush.deltas,drag.mode,{width:drag.object.width,height:drag.object.height});
                applyArtDrag(drag,next.mesh,next.pose);return;
              }
              if(brush&&(brush.pressureRadius||brush.pressureHardness)){
                const last=artEditorPoint(drag.object,brush.last,drag.matrix),step={x:cursor.x-last.x,y:cursor.y-last.y};
                brush.last=scenePoint(event);
                for(const vertex of drag.vertices){
                  const movement=vertex.mirrored&&brush.angle!==undefined?reflectArtVector(step,brush.angle):step;
                  const weight=artBrushWeight(vertex.distance??Infinity,values.radius,values.hardness)*pressure;
                  const previous=brush.deltas[vertex.id]??{x:0,y:0};
                  const origin=drag.deform?drag.deform(vertex.start):vertex.start;
                  const target={x:origin.x+previous.x+movement.x*weight,y:origin.y+previous.y+movement.y*weight};
                  const local=inverseArtEditorPoint(target,vertex.seed,drag.deform);
                  if(local){vertex.seed=local;brush.deltas[vertex.id]={x:target.x-origin.x,y:target.y-origin.y};deltas[vertex.id]={x:local.x-vertex.start.x,y:local.y-vertex.start.y};}
                }
                const mirrored=drag.symmetry?mirrorArtDeltas(deltas,drag.symmetry.pairs,drag.symmetry.axis):deltas;
                const next=editArtVertices(drag.object.artMesh!,drag.object.artPose??{},mirrored,drag.mode,{width:drag.object.width,height:drag.object.height});
                applyArtDrag(drag,next.mesh,next.pose);return;
              }
              if(brush){
                const last=artEditorPoint(drag.object,brush.last,drag.matrix);
                brush.travel=pressureTravel(brush.travel,{x:cursor.x-last.x,y:cursor.y-last.y},pressure);
                brush.last=scenePoint(event);
              }
              for(const vertex of drag.vertices){
                const origin=drag.deform?drag.deform(vertex.start):vertex.start;
                const delta=brush?brush.travel:{x:cursor.x-drag.cursor.x,y:cursor.y-drag.cursor.y};
                const movement=brush&&vertex.mirrored&&brush.angle!==undefined?reflectArtVector(delta,brush.angle):delta;
                const target={x:origin.x+movement.x*vertex.weight,y:origin.y+movement.y*vertex.weight};
                const local=inverseArtEditorPoint(target,vertex.seed,drag.deform);
                if(local)vertex.seed=local;
                deltas[vertex.id]={x:vertex.seed.x-vertex.start.x,y:vertex.seed.y-vertex.start.y};
              }
              const mirrored=drag.symmetry?mirrorArtDeltas(deltas,drag.symmetry.pairs,drag.symmetry.axis):deltas;
              const next=editArtVertices(drag.object.artMesh!,drag.object.artPose??{},mirrored,drag.mode,{width:drag.object.width,height:drag.object.height});
              applyArtDrag(drag,next.mesh,next.pose);return;
            }
            // Курсор помним всегда: кисть показывает свой радиус, даже когда не
            // ведёт, а ось симметрии видно сразу. Перерисовка — только когда
            // курсор действительно сдвинулся, иначе мышь с высоким поллингом
            // гоняла бы кадры впустую.
            const tool = propsRef.current.tool;
            if (tool === "warp" || tool === "deform" || (tool === "transform"&&artToolRef.current.pointTarget) || artToolRef.current.brush) {
              const world = scenePoint(event);
              const previous = hover.current;
              if (!previous || Math.hypot(world.x - previous.x, world.y - previous.y) > 1) {
                hover.current = world;
                markDirty();
              }
            } else if (hover.current) {
              hover.current = null;
              markDirty();
            }
            const current = interaction.current;
            if (!current) return;
            if (current.type === "pan") {
              const point = screenPoint(event);
              setCamera({ ...current.camera, x: current.camera.x + point.x - current.startX, y: current.camera.y + point.y - current.startY });
              return;
            }
            if (current.type === "marquee") {
              const point = screenPoint(event);
              const last = current.points.at(-1)!;
              if (Math.hypot(point.x - last.x, point.y - last.y) >= 2 || current.points.length === 1) {
                current.points.push(point);
              }
              marqueeRef.current = {
                shape: current.shape,
                start: current.start,
                current: point,
                points: current.shape === "lasso" ? [...current.points] : current.points,
              };
              markDirty();
              return;
            }
            if (current.type === "pen") {
              // Курсор снимаем сразу (событие живёт до конца обработчика), а
              // считаем — в ближайшем кадре: возьмёт самое свежее положение.
              const target = scenePoint(event);
              const { objectId, itemId, index } = current;
              queueLive(() => {
                const object = propsRef.current.preset.objects.find((item) => item.id === objectId);
                const item = object?.shape?.items.find((entry) => entry.id === itemId);
                if (!object || !item) return;
                const local = shapePoint(object, propsRef.current.frameRef.current, target);
                propsRef.current.onPenPoints?.(
                  object.id, item.id,
                  item.points.map((point, at) => (
                    at === index ? { x: roundPoint(local.x), y: roundPoint(local.y) } : point
                  )),
                  item.points.map((_, at) => smoothingOf(item, at)),
                  true,
                );
              });
              return;
            }
            if (current.type !== "drag") return;
            const point = scenePoint(event);
            if (Math.hypot(point.x - current.start.x, point.y - current.start.y) > 2) current.moved = true;
            let delta = { x: point.x - current.start.x, y: point.y - current.start.y };
            if (event.shiftKey) {
              // Ось выбирается один раз — по первому движению за порогом. Раньше
              // она пересчитывалась каждый кадр, и у диагонали объект дёргался
              // между осями.
              if (!current.axis && Math.hypot(delta.x, delta.y) > 3) {
                current.axis = Math.abs(delta.x) >= Math.abs(delta.y) ? "x" : "y";
              }
              delta = current.axis === "y"
                ? { x: 0, y: delta.y }
                : current.axis === "x"
                  ? { x: delta.x, y: 0 }
                  : { x: 0, y: 0 };
            } else {
              current.axis = null;
            }
            const { ids, initial } = current;
            queueLive(() => propsRef.current.onDragObjects(ids, initial, delta));
          }}
          onPointerUp={(event) => {
            if(event.pointerType==='pen'&&artBrush){updatePressure(0,0,null);markDirty();}
            if(groupDrag.current){const d=groupDrag.current;groupDrag.current=null;if(d.handle!=='pivot')propsRef.current.onDragEnd?.();markDirty();return;}
            if(axisDrag.current){axisDrag.current=null;markDirty();return;}
            if(transformDrag.current){transformDrag.current=null;propsRef.current.onDragEnd?.();markDirty();return;}
            const area=artArea.current;
            if(area){
              artArea.current=null;area.path.push(scenePoint(event));
              if(propsRef.current.primaryId===area.objectId)artSelection.current={objectId:area.objectId,ids:selectArtRegion(area.points,area.path,area.shape,area.previous,area.mode)};
              if(event.currentTarget.hasPointerCapture(event.pointerId))event.currentTarget.releasePointerCapture(event.pointerId);
              markDirty();return;
            }
            if(artDrag.current){finishArtDrag();markDirty();
              if(event.currentTarget.hasPointerCapture(event.pointerId))event.currentTarget.releasePointerCapture(event.pointerId);return;}
            const current = interaction.current;
            interaction.current = null;
            // Отложенная правка могла ещё не примениться: применяем до того,
            // как закрыть тягу, иначе последнее положение курсора потеряется.
            flushLive();
            if (isDragInteraction(current)) propsRef.current.onDragEnd?.();
            if (current?.type === "pen") propsRef.current.onPenDragEnd?.();
            if (current?.type === "marquee") {
              current.points.push(screenPoint(event));
              finishMarquee(current);
              marqueeRef.current = null;
              markDirty();
            }
            // Верхний объект выбирается только настоящим кликом: короткое
            // нажатие без движения, а не перетаскивание поверх выделения.
            if (current?.type === "drag" && !current.moved && current.pending) {
              propsRef.current.onSelect(current.pending, "replace");
            }
            if (event.currentTarget.hasPointerCapture(event.pointerId)) event.currentTarget.releasePointerCapture(event.pointerId);
          }}
          onPointerCancel={() => {
            updatePressure(0,0,null);
            axisDrag.current=null;
            if(groupDrag.current){const d=groupDrag.current;groupDrag.current=null;if(d.handle!=='pivot')propsRef.current.onDragEnd?.();}
            if(transformDrag.current){transformDrag.current=null;propsRef.current.onDragEnd?.();}
            artArea.current=null;
            if(artDrag.current)finishArtDrag();
            const current = interaction.current;
            interaction.current = null;
            marqueeRef.current = null;
            flushLive();
            if (isDragInteraction(current)) propsRef.current.onDragEnd?.();
            if (current?.type === "pen") propsRef.current.onPenDragEnd?.();
            markDirty();
          }}
          onContextMenu={event=>{event.preventDefault();if(floatingPaste.current){floatingPaste.current=null;markDirty();return;}const object=propsRef.current.preset.objects.find(o=>o.id===propsRef.current.primaryId);if(!object||!artToolRef.current.symmetry||artSelection.current.objectId!==object.id||!artSelection.current.ids.size)return;const matrix=objectMatrix(object,liveFrame(propsRef.current.preset)?.objects[object.id]??staticValues(object)),p=artEditorPoint(object,scenePoint(event),matrix),c=axisCenter(object),a=artToolRef.current.angle*Math.PI/180;if(Math.abs((p.x-c.x)*Math.cos(a)+(p.y-c.y)*Math.sin(a))<10/camera.current.zoom)setArtContext({x:event.clientX,y:event.clientY});}}
          onWheel={(event) => {
            event.preventDefault();
            const point = screenPoint(event);
            const scene = { x: (point.x - camera.current.x) / camera.current.zoom, y: (point.y - camera.current.y) / camera.current.zoom };
            const zoom = Math.min(4, Math.max(0.08, camera.current.zoom * Math.exp(-event.deltaY * 0.0012)));
            setCamera({ zoom, x: point.x - scene.x * zoom, y: point.y - scene.y * zoom });
          }}
        />
        <div className="scene-canvas-size" ref={sizeLabel}>
          {editingSize ? (
            <input
              className="scene-canvas-size-field"
              value={sizeDraft}
              autoFocus
              spellCheck={false}
              title="Ширина × высота холста, затем Enter"
              onChange={(event) => setSizeDraft(event.target.value)}
              onFocus={(event) => event.target.select()}
              onBlur={() => applyCanvasSize()}
              onKeyDown={(event) => {
                if (event.key === "Enter") applyCanvasSize();
                else if (event.key === "Escape") { setEditingSize(false); markDirty(); }
              }}
            />
          ) : (
            <button
              className="scene-canvas-size-text"
              title="Размер холста — нажмите, чтобы изменить"
              onClick={() => {
                setSizeDraft(formatCanvasSize(propsRef.current.preset.canvas));
                setEditingSize(true);
              }}
            >
              {formatCanvasSize(props.preset.canvas)}
            </button>
          )}
        </div>
      </div>

      </div>
      <div className="scene-statusbar">
        <span>
          <LocateFixed size={12} />
          {/* Перо без контура — это не поломка, а подсказка: где его взять. */}
          {props.tool === "pen" && !props.pen
            ? "Перо: выберите объект-фигуру с контуром «Перо» во вкладке «Фигура»"
            : props.tool==="transform"&&artPointTarget?"Точки: Shift+клик — выбор · V/M/L/B — инструмент · рамка — масштаб/поворот · Shift при тяге — пропорции/шаг угла":TOOL_HINT[props.tool]}
          {" · "}выделено: {props.selectedIds.length} · границы: {GUIDE_LABEL[props.bounds]} · пивоты: {GUIDE_LABEL[props.pivots]}
        </span>
        <div className="zoom-control">
          <button onClick={() => setCamera({ ...camera.current, zoom: Math.max(0.08, camera.current.zoom / 1.2) })}><ZoomOut size={13} /></button>
          <b>{zoomLabel}%</b>
          <button onClick={() => setCamera({ ...camera.current, zoom: Math.min(4, camera.current.zoom * 1.2) })}><ZoomIn size={13} /></button>
        </div>
      </div>
    </section>
  );
}

const TOOL_HINT: Record<SceneTool, string> = {
  transform: "Трансформ: точки — масштаб · грани — skew · крутилки — поворот · Ctrl — рамка · Alt — пивот · Shift — пропорции / центр",
  brush: "Кисть точек (B): перемещение вершин без смены режима; где нет редактируемых точек — без действия",
  move: "Перемещение меняет базовую позу",
  marquee: "Тяните рамку; Shift — добавить к выборке",
  lasso: "Обведите объекты; Shift — добавить к выборке",
  pivot: "Клик по спрайту задаёт пивот, по группе — точку вращения",
  pan: "Панорамирование",
  warp: "Деформация артмеша: перемещение вершин, кисть, симметрия; Shift+клик — выбор нескольких вершин",
  deform: "Правка сетки: Ctrl+клики — цепочка ручных рёбер · Shift+3 вершины — ручная грань · Alt+клик — удалить · Esc — выйти",
  pen: "Клик ставит точку между ближайшими; первая точка замыкает контур; Alt+клик — угол ⇄ кривая",
};

/** Объект считается выделенным, если выделен он сам или любой его предок. */
/**
 * Точки контура, который правит перо.
 *
 * Без них непонятно, где кончается линия и что можно потянуть: сама фигура
 * рисуется обычной заливкой.
 */
function drawPen(
  ctx: CanvasRenderingContext2D,
  preset: RigPreset,
  frame: RigFrame | null,
  pen: { objectId: string; itemId: string },
  zoom: number,
  handles: boolean,
): void {
  const object = preset.objects.find((item) => item.id === pen.objectId);
  const item = object?.shape?.items.find((entry) => entry.id === pen.itemId);
  if (!object || !item) return;
  const values = frame?.objects[object.id] || staticValues(object);
  const matrix = objectMatrix(object, values);
  const left = -object.pivot.x * object.width;
  const top = -object.pivot.y * object.height;
  ctx.save();
  ctx.transform(matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f);
  ctx.translate(left, top);
  // Линия контура поверх фигуры: без неё не видно, где именно проходит кривая.
  ctx.beginPath();
  traceItem(ctx, item);
  ctx.lineWidth = 1.4 / zoom;
  ctx.strokeStyle = PEN_LINE_COLOR;
  ctx.setLineDash([]);
  ctx.stroke();
  // Точки — только когда перо действительно правит: в других инструментах они
  // мешали бы смотреть на картинку.
  if (handles) {
    const radius = 4 / zoom;
    for (const [index, point] of item.points.entries()) {
      const smoothing = smoothingOf(item, index);
      ctx.beginPath();
      ctx.arc(point.x, point.y, radius, 0, Math.PI * 2);
      // Угол и кривая различаются цветом: тип точки видно без наведения.
      ctx.fillStyle = smoothing > 0 ? "#14171b" : "#e4bd7c";
      ctx.fill();
      ctx.lineWidth = 1.5 / zoom;
      ctx.strokeStyle = "#e4bd7c";
      ctx.stroke();
    }
  }
  ctx.restore();
}

/**
 * Тонкая обводка контуров выбранных фигур.
 *
 * Фигура рисуется заливкой, и на плоском цвете не видно, где кончается контур.
 * Обводка появляется при выделении и исчезает при снятии выбора — на сцене в
 * ролике её нет, это только подсказка редактора.
 */
function drawShapeOutlines(
  ctx: CanvasRenderingContext2D,
  preset: RigPreset,
  frame: RigFrame | null,
  zoom: number,
  selectedIds: string[],
): void {
  if (!selectedIds.length) return;
  ctx.save();
  ctx.strokeStyle = PEN_LINE_COLOR;
  ctx.lineWidth = 1 / zoom;
  ctx.setLineDash([5 / zoom, 4 / zoom]);
  for (const id of selectedIds) {
    const object = preset.objects.find((item) => item.id === id);
    if (!object || object.kind !== "shape") continue;
    const values = frame?.objects[object.id] || staticValues(object);
    const matrix = objectMatrix(object, values);
    ctx.save();
    ctx.transform(matrix.a, matrix.b, matrix.c, matrix.d, matrix.e, matrix.f);
    ctx.translate(-object.pivot.x * object.width, -object.pivot.y * object.height);
    for (const item of object.shape?.items ?? []) {
      ctx.beginPath();
      traceItem(ctx, item);
      ctx.stroke();
    }
    ctx.restore();
  }
  ctx.restore();
}

function roundPoint(value: number): number {
  return Number(value.toFixed(1));
}

function isSelectedTree(preset: RigPreset, objectId: string, selectedIds: string[]): boolean {
  if (!selectedIds.length) return false;
  const selected = new Set(selectedIds);
  if (selected.has(objectId)) return true;
  let current = preset.objects.find((object) => object.id === objectId)?.parentId ?? null;
  const visited = new Set<string>();
  while (current && !visited.has(current)) {
    if (selected.has(current)) return true;
    visited.add(current);
    current = preset.objects.find((object) => object.id === current)?.parentId ?? null;
  }
  return false;
}

/** Скрытые объекты по базовой позе с учётом скрытых родителей. */
function hiddenIds(preset: RigPreset): Set<string> {
  const byId = new Map(preset.objects.map((object) => [object.id, object]));
  const cache = new Map<string, boolean>();
  const isHidden = (id: string): boolean => {
    if (cache.has(id)) return cache.get(id)!;
    const chain: string[] = [];
    const seen = new Set<string>();
    let pointer: string | null = id;
    while (pointer && !seen.has(pointer) && !cache.has(pointer)) {
      seen.add(pointer);
      chain.push(pointer);
      pointer = byId.get(pointer)?.parentId ?? null;
    }
    let value = pointer ? cache.get(pointer) ?? false : false;
    for (const item of chain.reverse()) {
      const object = byId.get(item);
      value = object?.enabled === false || object?.base.visible === 0 || value;
      cache.set(item, value);
    }
    return cache.get(id) ?? true;
  };
  return new Set(preset.objects.filter((object) => isHidden(object.id)).map((object) => object.id));
}

/** Пунктирные рамки скрытых объектов, пока активен инструмент выделения. */
/** Цвет контура пера: та же тёплая гамма, что у ручек. */
const PEN_LINE_COLOR = "#e4bd7c";

/** Жест, который начался со снимка истории: его и надо закрыть на отпускании. */
function isDragInteraction(current: Interaction | null): boolean {
  return current?.type === "drag";
}

function drawHiddenOutlines(ctx: CanvasRenderingContext2D, preset: RigPreset, zoom: number) {
  const hidden = hiddenIds(preset);
  if (!hidden.size) return;
  ctx.save();
  ctx.strokeStyle = HIDDEN_COLOR;
  ctx.globalAlpha = 0.6;
  ctx.lineWidth = 1 / zoom;
  ctx.setLineDash([3 / zoom, 3 / zoom]);
  for (const id of hidden) {
    const object = preset.objects.find((item) => item.id === id);
    if (!object) continue;
    const corners = object.kind !== "group"
      ? objectOutline(object, staticValues(object))
      : groupBounds(preset, object.id);
    if (!corners?.length) continue;
    ctx.beginPath();
    corners.forEach((point, index) => index === 0 ? ctx.moveTo(point.x, point.y) : ctx.lineTo(point.x, point.y));
    ctx.closePath();
    ctx.stroke();
  }
  ctx.restore();
}

function drawGuides(
  ctx: CanvasRenderingContext2D,
  preset: RigPreset,
  frame: RigFrame | null,
  zoom: number,
  bounds: GuideMode,
  pivots: GuideMode,
  selectedIds: string[],
) {
  if (bounds === "off" && pivots === "off") return;
  const objects = preset.objects;
  const visible = (id: string) => (frame?.objects[id] || staticValues(preset.objects.find((object) => object.id === id)!)).visible !== 0;

  if (bounds !== "off") {
    ctx.save();
    ctx.lineWidth = 1 / zoom;
    for (const object of objects) {
      const selected = isSelectedTree(preset, object.id, selectedIds);
      if (bounds === "selected" && !selected) continue;
      if (bounds === "all" && !visible(object.id)) continue;
      const values = frame?.objects[object.id] || staticValues(object);
      const corners = object.kind !== "group"
        ? objectOutline(object, values)
        : groupBounds(preset, object.id);
      if (!corners?.length) continue;
      ctx.strokeStyle = selected ? BOUNDS_SELECTED : BOUNDS_COLOR;
      ctx.globalAlpha = selected ? 0.9 : 0.45;
      ctx.setLineDash(object.kind === "group" ? [4 / zoom, 3 / zoom] : []);
      ctx.beginPath();
      corners.forEach((point, index) => index === 0 ? ctx.moveTo(point.x, point.y) : ctx.lineTo(point.x, point.y));
      ctx.closePath();
      ctx.stroke();
    }
    ctx.restore();
  }

  if (pivots !== "off") {
    ctx.save();
    for (const object of objects) {
      const selected = isSelectedTree(preset, object.id, selectedIds);
      if (pivots === "selected" && !selected) continue;
      if (pivots === "all" && !visible(object.id)) continue;
      const values = frame?.objects[object.id] || staticValues(object);
      const center = transformPoint(objectMatrix(object, values), 0, 0);
      const size = (selected ? 6 : 4) / zoom;
      ctx.globalAlpha = selected ? 0.95 : 0.55;
      ctx.strokeStyle = PIVOT_COLOR;
      ctx.lineWidth = 1.2 / zoom;
      ctx.beginPath();
      ctx.moveTo(center.x - size, center.y);
      ctx.lineTo(center.x + size, center.y);
      ctx.moveTo(center.x, center.y - size);
      ctx.lineTo(center.x, center.y + size);
      ctx.stroke();
      if (object.kind === "group") {
        ctx.beginPath();
        ctx.arc(center.x, center.y, size * 0.7, 0, Math.PI * 2);
        ctx.stroke();
      }
    }
    ctx.restore();
  }
}

/** Подсветка всей выборки; у основного объекта дополнительно пивот и маркеры. */
function drawSelection(
  ctx: CanvasRenderingContext2D,
  preset: RigPreset,
  frame: RigFrame | null,
  zoom: number,
  selectedIds: string[],
  primaryId: string | null,
  pivotMode: boolean,
) {
  if (!selectedIds.length) return;
  const selected = new Set(selectedIds);
  ctx.save();
  ctx.strokeStyle = pivotMode ? "#e4bd7c" : "#81dbc5";
  ctx.fillStyle = pivotMode ? "#e4bd7c" : "#81dbc5";
  for (const id of selected) {
    const object = preset.objects.find((item) => item.id === id);
    if (!object) continue;
    const values = frame?.objects[object.id] || staticValues(object);
    const corners = object.kind !== "group"
      ? objectOutline(object, values)
      : groupBounds(preset, object.id);
    if (!corners?.length) continue;
    const primary = object.id === primaryId;
    ctx.globalAlpha = primary ? 1 : 0.7;
    ctx.lineWidth = (primary ? 1.5 : 1) / zoom;
    ctx.setLineDash([5 / zoom, 4 / zoom]);
    ctx.beginPath();
    corners.forEach((point, index) => index === 0 ? ctx.moveTo(point.x, point.y) : ctx.lineTo(point.x, point.y));
    ctx.closePath();
    ctx.stroke();
    if (!primary) continue;
    ctx.setLineDash([]);
    const box=!pivotMode&&object.kind==="shape"&&object.shape?shapeContentBounds(object.shape):null;
    const pivot = transformPoint(objectMatrix(object, values),box?box.x+box.width/2-object.pivot.x*object.width:0,box?box.y+box.height/2-object.pivot.y*object.height:0);
    const size = 7 / zoom;
    ctx.beginPath();
    ctx.moveTo(pivot.x - size, pivot.y); ctx.lineTo(pivot.x + size, pivot.y);
    ctx.moveTo(pivot.x, pivot.y - size); ctx.lineTo(pivot.x, pivot.y + size);
    ctx.stroke();
    ctx.beginPath();
    ctx.arc(pivot.x, pivot.y, 2.4 / zoom, 0, Math.PI * 2);
    ctx.fill();
  }
  ctx.restore();
}

/** Рамка или лассо поверх сцены — рисуется в экранных координатах. */
function drawMarquee(ctx: CanvasRenderingContext2D, marquee: Marquee | null) {
  if (!marquee) return;
  ctx.save();
  ctx.strokeStyle = "#9be3d1";
  ctx.fillStyle = "#82d5c12e";
  ctx.lineWidth = 1;
  ctx.setLineDash([4, 3]);
  if (marquee.shape === "rect") {
    const rect = boxFromPoints(marquee.start, marquee.current);
    ctx.fillRect(rect.minX, rect.minY, rect.maxX - rect.minX, rect.maxY - rect.minY);
    ctx.strokeRect(rect.minX, rect.minY, rect.maxX - rect.minX, rect.maxY - rect.minY);
  } else if (marquee.points.length >= 2) {
    ctx.beginPath();
    marquee.points.forEach((point, index) => index === 0 ? ctx.moveTo(point.x, point.y) : ctx.lineTo(point.x, point.y));
    ctx.stroke();
  }
  ctx.restore();
}

/**
 * Шахматка прозрачности: плитка 48×48, залитая одним прямоугольником.
 *
 * Раньше клетки рисовались поштучно — на холст 1920×1080 это около 1800
 * `fillRect` на каждый кадр, то есть сотня тысяч вызовов в секунду при живой
 * анимации. Плитка и узор кешируются на контекст: кадр стоит одного `fillRect`.
 */
let transparencyTile: HTMLCanvasElement | null = null;
const transparencyPatterns = new WeakMap<CanvasRenderingContext2D, CanvasPattern>();

function transparencyPattern(ctx: CanvasRenderingContext2D): CanvasPattern | null {
  const cached = transparencyPatterns.get(ctx);
  if (cached) return cached;
  if (typeof document === "undefined") return null;
  if (!transparencyTile) {
    const tile = document.createElement("canvas");
    tile.width = 48;
    tile.height = 48;
    const paint = tile.getContext("2d");
    if (!paint) return null;
    paint.fillStyle = "#292f35";
    paint.fillRect(0, 0, 24, 24);
    paint.fillRect(24, 24, 24, 24);
    transparencyTile = tile;
  }
  const pattern = ctx.createPattern(transparencyTile, "repeat");
  if (pattern) transparencyPatterns.set(ctx, pattern);
  return pattern;
}

function drawTransparency(ctx: CanvasRenderingContext2D, width: number, height: number) {
  const pattern = transparencyPattern(ctx);
  ctx.save();
  ctx.fillStyle = pattern ?? "#292f35";
  ctx.fillRect(0, 0, width, height);
  ctx.restore();
}

function drawGrid(ctx: CanvasRenderingContext2D, width: number, height: number, zoom: number) {
  const line = (step: number, color: string) => {
    ctx.strokeStyle = color;
    ctx.beginPath();
    for (let x = step; x < width; x += step) { ctx.moveTo(x, 0); ctx.lineTo(x, height); }
    for (let y = step; y < height; y += step) { ctx.moveTo(0, y); ctx.lineTo(width, y); }
    ctx.stroke();
  };
  ctx.save();
  ctx.lineWidth = 1 / zoom;
  line(50, GRID_COLOR);
  line(200, GRID_MAJOR);
  ctx.restore();
}

/** Файлы масок пресета: их отдаёт `MaskMedia`, чтобы видео-маска играла. */
function maskSources(preset: RigPreset): string[] {
  const sources: string[] = [];
  for (const object of preset.objects) {
    if (object.mask?.kind === "file" && object.mask.file) sources.push(object.mask.file);
  }
  return sources;
}
