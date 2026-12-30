# Контракт объектов и масок: WebView и нативная подготовка

Источник WebView: `src/render/rigCanvas.ts` и `src/render/mesh.ts`.
Источник нативной стороны: `experiments/native-window/rig-demo/src/static_project.rs`
и `project_inspect.rs`. Этот файл описывает поддерживаемое поведение, а не
готовность приложения. Проверки ниже выполняются автоматически в CI.

## Типы объектов

| Тип | WebView | Нативная подготовка | Что проверяется |
| --- | --- | --- | --- |
| `sprite` (по умолчанию) | рисует изображение, с mesh и маской | поддерживается | обычные тесты загрузки |
| `shape` | рисует фигуру или mesh-поверхность; `draw:false` не рисует | поддерживается; `draw:false` пропускается | тесты shape-масок |
| `media`, тип `image` | статичная картинка | поддерживается | Pillow/WebView фикстуры |
| `media`, тип `video` | кадр видео | отказ: `only static image media supported` | `webview_kinds_outside_native_contract_fail_closed` |
| `media`, тип `audio` | плейсхолдер в редакторе | отказ: тот же текст | тот же тест |
| `text` | рисует текст | отказ: `object kind text not supported` | тот же тест |
| `light` | рисует свет | отказ: `object kind light not supported` | `neutral_sprite_transform_order_and_disabled_parent` и тест `webview_kinds_outside_native_contract_fail_closed` |
| `group` | не рисует, только родитель | пропускается | тесты иерархии |

Неизвестный тип также отклоняется. Отключённые объекты и их потомки не
проверяются на тип, как и в WebView.

## Маски

| Тип | WebView | Нативная подготовка |
| --- | --- | --- |
| `points` | многоугольник, не менее 3 точек | поддерживается |
| `file` | картинка или видео-кадр, растягивается по рамке | поддерживается; видео-маски не декодируются |
| `shape` | текущая геометрия фигуры, включая mesh | поддерживается в ограниченном режиме; mesh-маски не в production preview |

## Нормализация масок

Источник: `src/render/shape.ts` (`normalizeMask`). Проверяется
`experiments/native-window/check-scene-normalization.mjs` в CI.

- `feather`: отрицательное и нечисловое значение становится `0`; численная
  строка (`'1'`) принимается как `1`.
- `invert`: принимается только логическое `true`; строка `'true'` даёт `false`.

## Свойства базы (живые контролы)

Нативная сторона принимает `baseBindings` только для полей `x`, `y`,
`rotation`, `sizeX`, `sizeY`, `skewX`, `skewY`, `opacity`, `layer`
(`project_properties.rs`). Остальные поля отклоняются с текстом
`unsupported base`. Это не список того, что WebView умеет анимировать вообще.

## Editor-picking: WebView и нативная подготовка

Источник WebView: `hitTest` в `src/components/Scene.tsx`. Нативный источник:
`preview_hit.rs` (`editor_modes`, `hit_editor`). Это разные правила выбора, и
они намеренно не сведены.

| Случай | WebView | Нативно |
| --- | --- | --- |
| Спрайт и медиа без mesh | прямоугольник в локальных координатах; текстура, маска и прозрачность не учитываются | видимый пиксель: альфа текстуры, маска и непрозрачность (`PickMode::Alpha`) |
| Спрайт с mesh | точка внутри треугольника деформированной геометрии | видимый пиксель по UV треугольника (`PickMode::Alpha`) |
| Спрайт с пустым mesh | не выбирается (ветка `artMesh` пропускает объект) | скрыт от выбора (`PickMode::Hidden`) |
| Фигура `shape` | рамка содержимого (`shapeContentBounds`); `draw:false` пропускается | альфа маски-фигуры (`PickMode::Alpha`), порог 1/255; `draw:false` пропускается |
| Выбранная фигура | ручка центра в радиусе 10 px / масштаб | не реализована (комментарий `preview_hit.rs`) |
| Невидимый объект (`visible` 0) | пропускается, кроме призраков при их показе | скрыт от выбора |

Итог: нативный редактор выбирает видимый пиксель, поэтому объект, скрытый
маской или прозрачный, пропускается, и выбирается видимый объект за ним. Это
сознательное расхождение с WebView: там выбор по геометрии, и объект под маской
выбирается. `PickMode::Geometry` оставлен как явная политика для тестов и
диагностики, редактор его не использует.

## Поля объекта и маски (по `src/types.ts`)

Источник полей: `RigObject`, `MediaSpec`, `ShapeSpec`, `MaskSpec`. «Отказ» значит,
что загрузчик сообщает об ошибке и не рисует объект без поля. «Игнорируется»
значит, что поле не влияет на вывод, и это явно записано здесь.

| Поле | Нативно | Где проверено |
| --- | --- | --- |
| `enabled`, `visible` из скрипта | учитываются; отключённые объекты и потомки не подготавливаются | `static_project.rs`, `preview_hit.rs` |
| `image`, `parentId`, `pivot`, `base`, `width`, `height` | поддерживается | `static_project.rs`, `project_inspect.rs` |
| `script` | выполняется rig-core | `project_motion.rs` |
| `baseBindings` | только поля из раздела «Свойства базы» | `project_properties.rs` |
| `dataBindings` (непустой) | отказ: `animation: dataBindings not supported` | тест `populated_data_bindings_are_refused_by_playback` |
| `deformParent`, `deformSources` | поддерживается | `inherited_deform.rs`, `animated_meshes.rs` |
| `artMesh`, `artPose` | поддерживается | `animated_meshes.rs` |
| `shape.items`, `fill`, `stroke`, `strokeWidth`, `draw` | поддерживается; `draw:false` пропускается | `shape_content.rs` |
| `shape.items[].smoothPoints`, `closed` | поддерживается, общий путь для фигур и масок | `static_masks.rs` (`add_path`) |
| `material`, `normal`, `colors`, `effects` (непустые) | отказ: `<поле> not supported`; пустые значения (`null`, `false`, `[]`, `{}`) игнорируются | тест `unsupported_fields_are_refused_only_when_non_empty` |
| `media` (тип `image`) | статичное изображение поддерживается | `static_project.rs` |
| `media` (тип `video`, `audio`) | отказ: `only static image media supported` | тест `webview_kinds_outside_native_contract_fail_closed` |
| `media`: `loop`, `autoplay`, `muted`, `fade`, `voices`, `repeat`, `volume`, `speed` | для статичного изображения не используются; паритет с WebView не сверен | — |
| `media`: параметры `play`, `speed`, `volume` | применяются только к видео и аудио, которые отклоняются | `inspector_catalog.rs` |
| `text` (kind) | отказ: `object kind text not supported` | тест `webview_kinds_outside_native_contract_fail_closed` |
| `light` (kind) | отказ: `object kind light not supported` | тот же тест |
| `transformFrame` | игнорируется: редакторская зона, по комментарию в `types.ts` геометрию не меняет | комментарий в `types.ts` |
| `mask.kind` `points`, `file`, `shape` | поддерживается | `static_masks.rs` |
| `mask.invert`, `mask.feather` | поддерживается | `static_masks.rs`, `static_project.rs` |
| `mask.origin` | игнорируется: влияет на перенос файла, не на вывод | — |

Параметры `mask`, `roughness`, `metallic`, `ao`, `emissive`, `ior` из `ParamName`
зависят от полей `material` и `mask`. Поля `material` отклоняются, а проверка
параметров маски описана в разделе «Маски».

## Не инвентаризировано

- Блок `states` объекта (`<поле>_states` в `src/engine/states.ts`): нативный
  загрузчик его не читает. Веса состояний для сетки приходят через переменные
  `states_art_w<N>_<M>`, которые вычисляет rig-core; это проверено тестом выбора
  по деформированной сетке (`project_playback.rs`). Сценарные переходы между
  состояниями отдельно не инвентаризированы: до инвентаризации их не считать
  поддержанными или отклонёнными.
- Анимированный GIF (`media`): загрузчик проекта его отклоняет
  (`animated GIF is not supported`, тесты в `static_project.rs` и
  `project_images.rs`). Выбор по анимированному GIF не согласован с воспроизведением
  и не поддержан: `gif_scene.rs` прямо об этом говорит. Поддержкой это не
  считается, до согласования отказ остаётся явным.
- Editor и overlay различаются в WebView; сравнение overlay-пути здесь не выполнено.
- Новые фикстуры с отключёнными предками, наследованием слоёв и каждой маской
  не добавлялись; существующие эталоны перечислены в `docs/NATIVE_FIRST_BLOCK_PLAN.md`.

## Что не закрыто

- Реальный GPU, GUI и DPI не проверены здесь.
- Видео и аудио требуют отдельной архитектуры; до её появления отказ явный.
- Текст и свет отказываются намеренно, пока не сравнены с WebView.
