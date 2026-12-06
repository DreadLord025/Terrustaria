# deep_proj_1 — сверка AI-армов снарядов (aiStyle / kinds 1–100) и модулей `projectile_ai_*` с C# `Projectile.cs`

Дата: 2026-12-06 · Режим: READ-ONLY · Рабочая копия: `C:\Users\DreadLord\Desktop\TR-WT\_integration`

Область сверки:

- `crates/tr-app/src/projectile.rs` — диспетчер `match data.ai_style` (`ProjectilePool::update`, приблизительно строки **35645–41307**), inline-армы стилей
  (`ai_style2`, `ai_style4`, `ai_ball_of_fire`, `ai_demon_scythe`, `ai_eye_fire`, `ai_aqua_scepter`, `ai_ice_block`, …) и общие хелперы (`kill_step`, `wind_tail`, `spawn_with_data_ai_owned`).
- `crates/tr-app/src/projectile_ai_*.rs` — модули, вызываемые из диспетчера (в т.ч. `projectile_ai001_a..e`, `projectile_ai_91_100`, `projectile_ai_style41/42/43/49/63/69/81/86/87/89/90`, `projectile_ai_powder`, `projectile_ai_light_pets`, `projectile_ai_boulder` и др.).
- Эталон: `decompiled/Terraria/Projectile.cs` — `AI()` (`:23199–…`), `AI_001`/`AI_010`/`AI_026`/… , `HandleMovement` (`:16775`, ветки `:19280–20012`), `Damage*`, `Kill`, `SetDefaults`, `AutomaticallyChangesDirection` (`:17281–17288`), `ShouldUseWindPhysics` (`:22110–22132`).

Метод: построчное чтение пар C#↔Rust с упором на (1) порядок и число RNG-вызовов, (2) арифметику позиций/центров/полукоробок, (3) порядок записи состояния и `return`-семантику. Ниже — подтверждённые расхождения; отдельно отмечены систематические документированные отклонения (dust/sound-скипы и их RNG-броски), которые не являются багами по принятой в проекте конвенции, но формально расходятся с C#-потоком RNG.

Обозначения severity: **Critical / High / Medium / Low / Info**.

---

## Найденные расхождения

### F1 — [Medium] Нет глобального переноса `AutomaticallyChangesDirection` (`Projectile.cs:17016–17026`); читающие `direction` армы стилей 2/8/18/23 не обновляют его

- Rust: `crates/tr-app/src/projectile.rs:3267,3269,3271` (`ai_style2`, лестница вращения), `:9384` (`ai_ball_of_fire`), `:9505` (`ai_demon_scythe`), `:15173` (`ai_eye_fire`); общий диспетчер `:41260–41269` обновляет `direction` **только для стиля 149**.
- C#: `Projectile.cs:17016–17026` — после `HandleMovement` для КАЖДОГО снаряда (кроме списка исключений `:17283`: стили 3/7/13 при `ai[0]==1`, 65/69/114/123/112/67/26/15/150, `manualDirectionChange`) выполняется `direction = sign(velocity.X)`. Поэтому в C# `base.direction` с 2-го тика отражает знак `velocity.X`.
- Суть: порт не имеет единой реализации этого пост-движенческого записи; каждая рука/модуль должна писать её сама. Армы стилей 2, 8 (кроме 502), 18, 23 `direction` не пишут и используют значение по умолчанию (`Projectile::default` `:1406 direction: 1`). Итог: для снарядов, летящих влево (или отражающих `velocity.X`), вращение/фейсинг расходятся с C#. Для `ai_style2` лестница (`:3267–3271`) умножает на `self.direction` — но раз он всегда 1, знак не меняется; у `ai_ball_of_fire`/`ai_demon_scythe` коэффициент `direction` вообще отброшен (см. F2/F3).
- Фикс: реализовать пост-движенческий `direction = sign(vel.x)` централизованно после движения в `ProjectilePool::update` (с исключениями `:17283` + `manual_direction_change`), либо гарантировать запись `self.direction` в каждом арме, читающем его (минимум стили 2/8/18/23). Предпочтителен централизованный вариант — он 1:1 повторяет C#.

### F2 — [Low] `ai_ball_of_fire` (aiStyle 8): вращение `rot += 0.3` игнорирует `base.direction`

- Rust: `crates/tr-app/src/projectile.rs:9384` — `self.rot += 0.3;` (ветка `else`, все виды кроме 502).
- C#: `Projectile.cs:24356` — `this.rotation += 0.3f * (float)base.direction;`.
- Суть: комментарий `:9375–9376` утверждает «ничего не пишет direction — Entity default 1», но C# обновляет `direction` глобально (F1), поэтому для шара огня, летящего влево, C# крутит `−0.3`, а Rust `+0.3`. Визуальное расхождение знака вращения (и направления спрайта).
- Фикс: `self.rot += 0.3 * self.direction as f32;` в паре с исправлением F1.

### F3 — [Low] `ai_demon_scythe` (aiStyle 18): вращение `rot += 0.8` игнорирует `base.direction`

- Rust: `crates/tr-app/src/projectile.rs:9505` — `self.rot += 0.8;`.
- C#: `Projectile.cs:25458` — `this.rotation += (float)base.direction * 0.8f;`.
- Суть: та же ошибка, что F2 (стиль 18 не в списке исключений `:17283`, значит `direction` в C# следует за знаком `velocity.X`).
- Фикс: `self.rot += 0.8 * self.direction as f32;` (+F1).

### F4 — [Info] `ai_style2` (aiStyle 2) теряет RNG-бросок `Main.rand.Next(5)` для kind 93 — ветка для 93 в порте недостижима (нет `proj_data`-строки)

- Rust: `crates/tr-app/src/projectile.rs:3541–3542` — в хвосте `_ =>` есть `if self.kind == 93 { 28.0 + rng.next_range(0, 6) }`, но блока `if (type == 93 && Main.rand.Next(5) == 0)` (C# `:23211`) **нет**.
- C#: `Projectile.cs:23211–23218` — для `type == 93` **каждый тик** сначала `Main.rand.Next(5)`, затем хвостовой `28 + Main.rand.Next(6)` (`:23662–23665`). Итого 2 броска/тик для kind 93, порт — 1.
- Суть: **kind 93 в порте не имеет `proj_data`-строки** (нет константы `= 93` в `projectile/data.rs`; `grep` по `= 93;` пуст), поэтому ветка `kind == 93` в `ai_style2` **мёртвая** и в рантайме не срабатывает; расхождение RNG сейчас теоретическое. Если строку для 93 когда-нибудь добавят, порядок бросков разойдётся с C# и траектория (задержка гравитации) будет иной. Отметить как «мёртвая ветка / риск при появлении строки», severity фактически Info.
- Фикс (при добавлении строки kind 93): потреблять `let _ = rng.next_range(0, 5);` в позиции C# `:23211` перед хвостовым `Next(6)`; иначе — оставить как документированный разрыв.

### F5 — [Low] `ai_style2` kind 166 (Snowball): пропущен гейт `this.owner == Main.myPlayer`

- Rust: `crates/tr-app/src/projectile.rs:3460–3461` — `if self.ai[1] == 1.0 { … }` без проверки владельца.
- C#: `Projectile.cs:23568` — `if (this.owner == Main.myPlayer && this.ai[1] == 1f) { … }`.
- Суть: для не-локально-владеемого 166 (owner != local) C# не выполняет скан town-NPC и не убивает снаряд; Rust выполняет. В одиночной игре 166 — дружественный (owner 0), поэтому практического эффекта почти нет, но при иных owner — расхождение.
- Фикс: добавить `&& self.owner == local_owner` к условию (нужен `local_owner`-параметр в `ai_style2`).

### F6 — [Low] `ai_style2` kind 861 (Glowstick): `localAI[0]++` и скан подбора без гейта `Main.myPlayer == this.owner`

- Rust: `crates/tr-app/src/projectile.rs:3336–3360` — `local_ai[0] += 1.0` и скан игрока выполняются безусловно.
- C#: `Projectile.cs:23431` — весь блок (`localAI[0]++`, кап 30, скан 255 игроков и `Kill`) обёрнут в `if (Main.myPlayer == this.owner)`.
- Суть: для чужого owner Rust двигает таймер и может убить снаряд на пересечении. В SP у 861 owner=0, поэтому расхождение латентное; фикс — гейт по `local_owner`.
- Фикс: обернуть блок в `if self.owner == local_owner`.

### F7 — [Low/Info] `ai_style2` kind 968 / 54 / 162·281·240: пропущены RNG-броски скипнутых dust/gore (документировано)

- Rust: `crates/tr-app/src/projectile.rs:3216–3226` (doc), `:3252–3258` (968), `:3540–3556` (54), `:3295–3310` (162/281), `:3311` (240).
- C#: `Projectile.cs:23229–23231` (968: 16×`NextFloat`), `:23685` (54: `Next(20)`), `:23312`/`:23357`/`:23402` (162/281/240: gore `Next(61,64)`), `:23541` (spark `Next(100)`).
- Суть: пропуск бросков — заявленная конвенция «не рендерим эффект — не тратим бросок» (`ANALYSIS`), но поток RNG у C# и Rust расходится. Для 54/162/240 это стоит **после** поведенческих бросков тика, поэтому на траекторию не влияет (kind 968 — одноразовый 16-бросок на первом тике). Отметить как информационное расхождение.
- Фикс: оставить как документированное отклонение либо (для строгого 1:1) потреблять броски в позициях C#.

### F8 — [Info] Гейт `Main.windPhysics` в голове aiStyle 2 заменён на «wind != 0»

- Rust: `crates/tr-app/src/projectile.rs:3243–3245` — `if wind != 0.0 { self.vel.x += wind * WIND_PHYSICS_STRENGTH; }`.
- C#: `Projectile.cs:23207–23210` — `if (Main.windPhysics) { velocity.X += Main.windSpeedCurrent * Main.windPhysicsStrength; }`.
- Суть: порт проверяет ненулевой ветер, а не флаг `Main.windPhysics`. При выключенной physics-опции с ненулевым `windSpeedCurrent` Rust добавит импульс, C# — нет. Плюс общий хвост `:16777` (`uses_wind_physics`, `.projectile.rs:41275`) добавляет ветер повторно — и в C# style 2 действительно попадает дважды (`ShouldUseWindPhysics` `:22113` + голова `:23207`), так что двойное применение согласовано; расходится только гейт флага.
- Фикс: передавать признак `wind_physics_enabled` и гейтить голову по нему (либо задокументировать, что physics всегда включён в порте).

### F9 — [Low] `uses_wind_physics` уже C#-списка `ShouldUseWindPhysics` (aiStyle 1/10/14/16/17/21/32/33/34/35/49/72/93/96/106 без хвостового ветра)

- Rust: `crates/tr-app/src/projectile.rs:20378–20380` — `matches!(ai_style, 2 | 8 | 24 | 28 | 29)`.
- C#: `Projectile.cs:22110–22132` — список aiStyle включает также 1/10/14/16/17/21/32/33/34/35/49/72/93/96/106.
- Суть: для этих aiStyle (у порта есть армы: 1-стрелы, 14-копья, 16-бомбы, 17-надгробия, 21-ноты, 10/32/33/34/35/49/72) хвостовой ветер C# (`:16777`) не применяется в Rust → позиция по X расходится на открытом воздухе. Комментарий `:20372–20377` признаёт это как «поздняя фаза».
- Фикс: расширить `uses_wind_physics` до точного C#-списка (осторожно: головы армов стилей 2/8 и т.п. могут применять ветер сами — не задвоить; хвост общий).

---

## Что проверено и совпадает 1:1 (или совпадает по поведению при документированных skip'ах)

| Стиль / модуль | Rust | C# | Вердикт |
|---|---|---|---|
| 2 (`ai_style2`) | `projectile.rs:3231–3564` | `23205–23689` | логика/константы совпадают; расхождения F1/F4/F5/F6/F7/F8 |
| 3 (`ai_boomerang_full`) | `projectile.rs:6691…`, `:35890–35913` | `AI_003_Boomerang` `:38866…` | выборочно — совпадает |
| 4 (`ai_style4` / `vilethorn_step`) | `projectile.rs:3579–3689`, `:26383–26401` | `23694–23828` | позиция спавна (`pos + vel + half`), `Next(2)`-флип 150–152, `Next(2)`-кап 493/494, ×1.25 damage — совпадают |
| 6 (`projectile_ai_powder`) | модуль | `24100–24228` | 1:1, включая 180-тик, конверсии, `wants_sapling_grow`, RNG-каунт (тесты 180/240/350) |
| 8 (`ai_ball_of_fire`) | `projectile.rs:9332–9487` | `24233–24362` + `HandleMovement :19573` | совпадает, кроме F2 |
| 11 (`projectile_ai_light_pets`) | модуль | `24371–24500` | совпадает (фейри 4-тик, `Next(6)`, 800/70/50/4, орбита; dead-owner kill) |
| 12 (`ai_aqua_scepter`) | `projectile.rs:9530–9611` | `24501–24635` | совпадает; RNG гейты `Next(3)`/`Next(2)`/`Next(8)` сохранены (в отличие от F4-класса) |
| 18 (`ai_demon_scythe`) | `projectile.rs:9497–9516` | `25367–25476` | совпадает, кроме F3 |
| 21 (`ai_music_note`) | `projectile.rs:8699–8740` | `25585–25606` + bounce `:19299` | совпадает (в т.ч. direction из vel.x) |
| 22 (`ai_ice_block`) | `projectile.rs:9630–9768` | `25607–25860` | фазы, probe-убийства, `PlaceTile` — совпадают (выборочно) |
| 23 (`ai_eye_fire`) | `projectile.rs:15154–15175` | `25861–25935` | counter/rot совпадают; direction не обновляется (F1) |
| 24 (`ai_crystal_storm_dust`) | `projectile.rs:9808–9889` | `25936–26014` | 1134/94/1114/дефолт drag·fade — совпадают; см. ниже про wet-kill 1114 |
| 41 (`projectile_ai_style41`) | модуль | `27784–27792` | 1:1 (`Next(3)`, `rot += vel.x·0.01`) |
| 42 (`projectile_ai_style42`) | модуль | `27793–27859` | 1:1 (плейсмент, int-полукоробки, chase, cooldown 40) |
| 43 (`projectile_ai_style43`) | модуль | `27860–27892` | 1:1 (`+3.14`, 8×dust-157 + post-`NextFloat`, hue) |
| 49 (`projectile_ai_style49`) | модуль | `28243–28322` | 1:1 (corpse-состояния, soundDelay 3000, `Next(61,64)`) |
| 91–100 (`projectile_ai_91_100`) | модуль | `32515–33164`, `AI_100_Medusa :44476` | выборочно — совпадает по структуре |

Замечание по style 24 (kind 1114): C# `:25979` выполняет `if (base.wet) Kill()`, Rust `ai_crystal_storm_dust` (`:9857–9870`) этого не делает, полагаясь на общий `wet_block` пула (`:41303`). Стоит подтвердить, что `wet_block` действительно убивает 1114 (иначе — Low-баг: Daybloom-шард не гаснет в воде). В этом проходе на 100% не подтверждено.

---

## Систематические документированные отклонения (не баги по конвенции проекта)

1. **Dust/gore/sound-скипы вместе с их RNG-бросками.** В десятках армов (`ai_style2`, `ai_ball_of_fire`, `projectile_ai_powder` и др.) невизуальные эффекты пропущены, и их `Main.rand`-броски тоже не потребляются (`ANALYSIS`). Это меняет поток RNG относительно C#, но обычно не траекторию. Пример обратного — `ai_aqua_scepter` (`:9569–9601`) сохраняет гейты `Next(3)/Next(2)/Next(8)`, что показывает отсутствие единой политики: там, где бросок влияет на детерминизм последующих бросков, его сохраняют.
2. **Отсутствие глобального `AutomaticallyChangesDirection`** (F1) — каждый арм сам отвечает за `direction`.
3. **Порт всегда кладёт `direction = 1` при спавне** (`spawn_with_data_ai_owned`, `projectile.rs:23494–23563`, default `:1406`), тогда как C# после первого тика выставляет `sign(velocity.X)`.

---

## Рекомендации (приоритет)

1. Централизованно портировать `AutomaticallyChangesDirection` (`Projectile.cs:17016–17026`, исключения `:17283`) — это закрывает F1 и делает F2/F3 тривиальными.
2. Добавить `* self.direction as f32` в `ai_ball_of_fire:9384` и `ai_demon_scythe:9505` (F2/F3).
3. Kind 93 сейчас без строки `proj_data` (F4 — мёртвая ветка); если строку добавят — потреблять `Next(5)` перед хвостовым `Next(6)`.
4. Гейт по `local_owner` для 166 и 861 в `ai_style2` (F5/F6).
5. Расширить `uses_wind_physics` до списка `Projectile.cs:22110–22132` и гейтить голову aiStyle 2 по флагу `windPhysics` (F8/F9).
6. Подтвердить wet-kill 1114 (style 24) или добавить его явно.

---

## Покрытие и ограничения

- Глубоко (построчно, пары C#↔Rust) сверены: стили **2, 4, 8, 12, 18, 21, 22, 23, 24, 41, 42, 43, 49**, модули **`projectile_ai_powder`, `projectile_ai_light_pets`, `projectile_ai_style41/42/43/49`**, и структура диспетчера `1–100`.
- Выборочно/по структуре: **1 (слайсы `ai001_a..e`), 3, 5, 6, 10, 11, 13, 14, 16, 17, 19, 25, 26, 27, 28, 29, 30–40, 44–48, 50–90, 91–100** и соответствующие модули (`projectile_ai_chain`, `projectile_ai_thrown`, `projectile_ai_boulder`, `projectile_ai_91_100`, …). Для них подтверждена архитектура «диспетчер → модуль», но не каждый числовой литерал/бросок проверен индивидуально в этом проходе.
- READ-ONLY: файлы игры не изменялись; записан только этот отчёт.
