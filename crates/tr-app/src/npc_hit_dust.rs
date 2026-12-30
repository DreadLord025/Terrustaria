//! W4-g62 — the NPC HIT dust lane: `NPC.HitEffect`'s LIVE (`life > 0`)
//! per-kind dust arms (`NPC.cs:82647-91094`), reached from
//! `NPC.StrikeNPC_Inner`'s `HitEffect(hitDirection, num)` tail
//! (`NPC.cs:82474-82480`). The DEATH halves of the same arms are
//! W4-g59/g60's lane, the spawn-side dust g61's, the hit sounds c13's
//! (`strike_hit_cue`/`queue_hit_effect_sound`). The gore BODIES are
//! the gore lanes' (d55/e5/f10/f5) EXCEPT the FOUR hit-half bodies
//! batch 35 owns (`:87667`/`:88082`/`:88086`/`:89797` — the f5
//! research/111 hand-off, unowned after the f10-overrun delete);
//! where another lane's gore call sits between dust draws its
//! ARGUMENT draws are consumed here in C# order (the W4-e2 split
//! precedent).
//!
//! Contract (the S1-E-1 pool + d50's DustPool, `tr_core::particles`):
//! the strike captures a [`HitDustSnapshot`] at the C# `HitEffect` call
//! moment — AFTER the damage write and the knockback (`NPC.cs:82218-
//! 82471` precede `:82480`), so `life` is post-damage and `vx/vy` are
//! post-knockback. The sim drains the queue in `update_npcs` and every
//! draw rides the `UpdateNPCs` stream in C# statement order through the
//! verbatim `DustPool::new_dust` (`Dust.cs:76-263`): explicit `Main.rand`
//! argument/gate draws FIRST, then the pool internals, then the
//! post-spawn writes (the sentinel slot 6000 takes the writes exactly
//! like the C# when the pool refuses).
//!
//! RNG deviation (recorded, the W-10 gallop precedent): the C# runs
//! `HitEffect` inside the STRIKE's swap (`UpdatePlayers` for melee,
//! `UpdateProjectiles` for the projectile walk); the port's drain rides
//! `UpdateNPCs` after the tick — the draw SEQUENCE per strike is
//! identical, the stream placement is the documented pool-pass fold
//! (docs/ANALYSIS.md "The NPC hit-dust lane (W4-g62)").
//!
//! CITATION BASELINE: the bare `:NNNNN` figures below and in the body
//! comments are the historical batch site ids (taken from the
//! pre-1.4.6.2 decompile the lane was audited against); against the
//! shipped decompiled/Terraria/NPC.cs (1.4.6.2) they are stale by about
//! +1000..+1250 lines and MUST NOT be resolved as line numbers — the
//! arms are identified by their NPC type ids. Current 1.4.6.2 anchors:
//! HitEffect 82647-91094, StrikeNPC_Inner HitEffect calls 82474/82480,
//! slime family 85832-85890 (gel NewDust :85862), gold critters
//! 85748-85764, 516 84047-84062, 519 84063-84081 (SelectRandom :84072),
//! 522 84082-84097, 657 82968-83012 (live 82993-83011), 658-660
//! 83013-83046, 667 83047-83079 (live gore :83065-83070), 676
//! 83080-83102, 405/406 84491-84514 (death 84515-84559), 402 live
//! 84651-84686 (death 84687-84723), 370 85369-85376, 372/373
//! 85317-85325, 374/375 86360-86369, 576/577 83415-83423, 564/565
//! 83452-83460, 578 83481-83489, 583-585 83737-83759, 541 83594-83616,
//! 546 83642-83664, 112/666 86515-86532, demon-eye 87584-87592, zombie
//! group 88072-88102 (186 gate 88080-88082, 632 gate 88084-88086), bat
//! 86930-86938, Eater-of-Souls 88648-88656, hornet 90962-90970,
//! skeleton 89675-89683, goblin 90808-90816, mimics 89921-89953,
//! 25 sphere 90780-90793, 33 sphere 90794-90807, 30/665 90948-90961,
//! 690 82785-82791. Reference anchors: Dust.NewDust Dust.cs:76-263,
//! Utils.RotatedByRandom Utils.cs:1777-1780, Utils.SelectRandom
//! Utils.cs:2620, NPCID.Sets.IsGoldCritter NPCID.cs:4458,
//! NPCID.Sets.TrailingMode NPCID.cs:4769, NPCID.Sets.TrailCacheLength
//! NPCID.cs:4809, AI_121_QueenSlime_GetDustColor NPC.cs:45675-45680.
//!
//! Batch ledger (C# `Dust.NewDust*` line = site id), batch 1:
//! - 85862 — the slime family's live gel (`:85832-85890`, types
//!   1/16/71/244/535): `dmg/lifeMax*100` × dust 4, alpha/color ride the
//!   NPC's own rows.
//! - 87590 — the demon-eye family (`:87584-87592`, types 2/190-194/
//!   317/318): ×100 dust 5.
//! - 88078 — the zombie/critter group (`:88072-88102`): ×100 dust 5,
//!   then the 186/632 gore-gate `Next(5)` draws + the GATED BODIES
//!   242/1217 (batch 35), the
//!   187 SlimedZombie extra loop and the 590/591 dry triple.
//! - 86957 — the 187 extra ×200 dust 4 (alpha 125, blue, height 24).
//! - 86964 — the 590/591 `!wet` 3 × dust 6 (same tint, height 24).
//! - 86936 — the bat group (`:86930-86938`, 49/51/93/150/152/226): ×30
//!   dust 5.
//! - 89681 — the skeleton group (`:89675-89683`): ×50 dust 26.
//! - 90814 — the goblin group (`:90808-90816`, 26/27/28/29/73/111):
//!   ×100 dust 5.
//! - 88654 — the Eater-of-Souls group (`:88648-88656`, 6/94/166): ×100
//!   dust 18, alpha/color/scale ride the NPC.
//! - 90968 — the hornet group (`:90962-90970`, 42/176/205/231-235):
//!   ×100 dust 18, alpha/color/scale ride the NPC.
//! Batch 2 (the slime-variant/jellyfish/lava/boss/sphere arms):
//! - 85415 — Crimslime 183 (`:85409-85417`): ×100 dust 136, (0,0),
//!   this.alpha/color.
//! - 85433 — CorruptSlime 81/121 (`:85427-85435`): ×100 dust 14, (0,0).
//! - 85484 — IlluminantSlime 120/137/138 (`:85478-85487`): ×50 dust 71,
//!   (0,0), alpha 200, velocity ×1.5.
//! - 85343/85345 — IceSlime 147/184 (`:85337-85347`): ×50 PAIRS — dust
//!   76 noGravity + dust 4 (97,200,255,100) alpha 100.
//! - 85549 — the jellyfish trio 63/64/103 (`:85534-85551`): ×50 dust 4,
//!   the per-type tint.
//! - 85568 — LavaSlime/Hellbat 59/60/151 (`:85562-85575`): ×80 dust 6,
//!   (2·dir,-1), this.alpha, scale 1.5, per-dust Next(8)!=0 → noGravity.
//! - 85676 — King Slime 50 (`:85670-85679`): ×300 dust 4, alpha 175,
//!   (0,80,255,100).
//! - 90785/90789 — the Burning Sphere 25 (`:90780-90793`): 20 PAIRS of
//!   dust 6 at (-vx·0.2,-vy·0.2), alpha 100 — scale 2 noGravity ×2, then
//!   scale 1 ×2 (the Item10 cue is c13's lane).
//! Batch 3 (the remaining spheres + the caster/boss live arms):
//! - 90799/90803 — the Water Sphere 33 (`:90794-90807`): the 20-pair
//!   dust-172 shape, scales 1.2/0.6.
//! - 90953/90957 — the Chaos Ball 30/665 (`:90948-90961`): the 20-pair
//!   dust-27 shape, scales 2/1.
//! - 89481/89482 — Meteor Head 23 (`:89470-89485`): ×100 — the Next(2)
//!   25/6 selector BEFORE the spawn, then the dust-6 velocity pair
//!   (vx·0.2, vy·0.2) alpha 100 scale 2 noGravity.
//! - 89509 — Fire Imp 24 (`:89503-89512`): ×100 dust 6 at (vx,vy),
//!   alpha 100 scale 2.5 noGravity.
//! - 85375 — Duke Fishron 370 (`:85369-85376`): ×100 dust 5.
//! - 85323 — Sharkron 372/373 (`:85317-85325`): ×100 dust 5.
//! - 86527 — Wandering Eye 133 (`:86521-86534`): ×100 dust 5 (the
//!   half-life eye-pop latch `:86529-86533` is draw-free — batch 35
//!   owns the gore-1 body + the strike-time localAI[0] write).
//! Batch 4 (the boss/worm live arms):
//! - 87279 — Eye of Cthulhu 4 (`:87275-87284`, the 4/126/125 group):
//!   ×100 dust 5.
//! - 87345 — Servant of Cthulhu 5 (`:87341-87350`): ×50 dust 5.
//! - 87594 — the Giant Worm 10/11/12 (`:87590-87599`): ×50 dust 5.
//! - 87560 — the Devourer 7/8/9 (`:87556-87565`): ×100 dust 18,
//!   alpha/color/scale ride the NPC.
//! - 87626 — the Eater of Worlds 13/14/15 (`:87622-87631`): ×100 dust
//!   18, alpha/color/scale.
//! - 88913 — the Wyvern 87-92 (`:88909-88919`): ×50 dust 16, (0,0),
//!   scale 1.5, velocity ×1.5, noGravity.
//! - 87362 — the Wall of Flesh 113/114 (`:87358-87366`): FLAT 20 dust 5
//!   (the every-segment death fan `:82470-82476` is g60's).
//! - 87414 — the Hungry 115/116 (`:87410-87418`): FLAT 5 dust 5.
//! - 87440 — the Leech 117-119 (`:87436-87444`): FLAT 5 dust 5.
//! - 87485 — Queen Bee 222 (`:87481-87489`): ×100 dust 18,
//!   alpha/color/scale.
//! Batch 5 (the Martian/solar live arms — two shapes):
//! - 84308/84328/84368/84388/84456 — the martian grunts
//!   (382/390/383/385/386/389, `:84302-84468`): the
//!   `dmg/(lifeMax·50)` bound, dust 227 (dir,-1).
//! - 84348/84408/84431/84477/84509 — the ForceBubble 384 (`:84342-84351`,
//!   ×50), the Tesla Turret 387 (`:84402-84411`, ×20), the Martian Walker
//!   520 (`:84425-84434`, ×20), the Martian Drone 388 (`:84470-84479`) and
//!   the Martian Probe 399 (`:84502-84511`): dust 226 at (-dir,-1),
//!   post-spawn position Lerp(pos, Centre, 0.25) + scale 0.5. The Drone/
//!   Probe rows guard the dust on `life > 0` and use the grunt divisor
//!   (`:84474`/`:84506`); their `life == 0` gore sub-arm (605/606,
//!   898/899) is the death lane's.
//! Batch 6 (the solar pillar's gated-child live arms — ×20 dust 241 +
//! the Next-gated dust-6 child, noGravity/scale 1.5/fadeIn 1/vel ×3):
//! - 82791/82794 — 518/416 (`:82785-82800`), Next(4)==0.
//! - 82829/82832 — 419 (`:82823-82838`), Next(4)==0.
//! - 82890/82893 — 415 (`:82884-82899`), Next(4)==0.
//! - 82924/82927 — 417 (`:82918-82933`), Next(4)==0.
//! - 82965/82968 — 418 (`:82959-82974`), Next(2)==0 (the tighter gate).
//! Batch 7 (the Vortex pillar's gated-child live arms — dust 241 parent
//! + the Next-gated dust-229 child, the same four post-writes):
//! - 83045/83048 — Vortex Hornet Queen 426 (`:83039-83054`), ×50,
//!   Next(4)==0.
//! - 83092/83095 — Vortex Hornet 427 (`:83086-83101`), ×20, Next(2)==0.
//! - 83131/83134 — Vortex Soldier 429 (`:83125-83140`), ×20, Next(4)==0.
//! - 83213/83216 — Vortex Rifleman 425 (`:83207-83222`), ×20, Next(4)==0.
//! - 83253 — Vortex Larva 428 (`:83247-83254`), ×20, NO child gate live
//!   (the 229/240 selector is death-half only).
//! Batch 8 (the Nebula pillar's gated-child live arms — dust 249 parent
//! + the Next-gated dust-242 child, the same four post-writes):
//! - 83280/83283 — Nebula Soldier 424 (`:83274-83289`), ×20, Next(4)==0.
//! - 83318/83321 — Nebula Beast 423 (`:83312-83327`), ×50, Next(4)==0.
//! - 83351/83354 — Nebula Headcrab 421 (`:83345-83360`), ×20, Next(2)==0.
//! - 83384/83387 — Nebula Brain 420 (`:83378-83393`), ×20, Next(2)==0.
//! Batch 9 (the Stardust pillar's live arms):
//! - 84499 — the Stardust Cells 405/406 (`:84491-84514`): the
//!   `10 + dmg/10` ring, dust 229 in the width/4 centre box; the DEAD
//!   vector10's NextDouble + Next(24,41) draws are KEPT (computed never
//!   used — the d50 235 precedent), the position re-anchors on the
//!   normalized spawn offset × num161 × scale − 4, velocity ×2 (i<30)
//!   or the Next(45,91) draw, scale 0.7 + NextFloat.
//! - 83487/83490 — Stardust Spider Big 409 (`:83481-83492`): ×50 dust
//!   17 + Next(4)==0 → dust-229 noGravity child (NO other post-writes).
//! - 83514/83517 — Spider Small 410 (`:83508-83519`): ×10, same shape.
//! - 83538/83541 — Jellyfish Big 407 (`:83532-83543`): ×50 dust 17
//!   scale 0.75 Transparent + Next(2)==0 child.
//! - 83640/83643 — Stardust Soldier 411 (`:83634-83645`): ×20, the
//!   Next(4) shape.
//! RESOLVED (the g60 ring landed): the Stardust Worm 402's LIVE arm
//! (`:83565-83598`, batch 34) now rides `Npc.old_pos` — the head pair
//! per ×3 iteration, then the per-slot Next(4)-gated trail with the
//! zero-break INSIDE the gate; g60 owns the DEATH half (`:83599-83632`,
//! a different site — the keep-one merge composes).
//! Batch 10 (the desert/misc live arms):
//! - 83764/83767 — the sandwalker group 524-527 (`:83740-83773`): ×20
//!   dust 5 + Next(4)==0 && child>0 → the per-type child (524 has NONE —
//!   the gate draw still rides), the four post-writes.
//! - 83809 — 528/529 (`:83797-83810`): ×20 dust 5, gate-free.
//! - 83830 — 530/531 (`:83824-83831`): ×30 dust 250, alpha 100.
//! - 83852 — Desert Spirit 532 (`:83846-83853`): ×50 dust 5, alpha 100.
//! - 83873 — Desert Djinn 533 (`:83867-83876`): ×50 dust 27, (0,0),
//!   alpha 50 scale 1.5, velocity ×2 + noGravity (the death fadeIn is
//!   g60's).
//! - 83895 — 460 (`:83889-83896`): ×100 dust 5.
//! - 83917/83939 — 477/479 (`:83911-83940`): ×100 dust 237.
//! Batch 11 (the critter/zombie-variant live arms):
//! - 86648 — 252 (`:86642-86650`): ×100 dust 5.
//! - 86665 — 489/586 (`:86659-86667`): ×100 dust 5.
//! - 86696 — 534 (`:86690-86698`): ×100 dust 5.
//! - 86716 — 490 (`:86710-86718`): ×100 dust 5.
//! - 86736 — the shark group 65/542-545/692 (`:86730-86738`): ×150
//!   dust 5.
//! - 86793 — 195/196 (`:86787-86795`): ×150 dust 5.
//! - 86811 — 198/199 (`:86807-86815`): ×150 dust 5.
//! - 86834 — 206 (`:86828-86836`): ×150 dust 137.
//! - 86854 — 342 (`:86848-86856`): ×100 dust 0.
//! - 86874 — the Zombie Elf trio 338-340 (`:86868-86876`): ×100 dust 5.
//! Batch 12 (the town-NPC live arms — ×100 dust 5, (dir,-1); the death
//! halves' shimmer gore rows are g60/d55's):
//! - 87658 — Merchant 17 (`:87652-87660`).
//! - 88288 — Nurse 18 (`:88282-88291`).
//! - 88311 — Arms Dealer 19 (`:88305-88313`).
//! - 88331 — Demolitionist 38 (`:88325-88333`).
//! - 88354 — Dryad 20 (`:88348-88356`).
//! - 88374 — Dye Trader 207 (`:88368-88376`).
//! - 88397 — Party Girl 208 (`:88391-88399`).
//! - 88082 — Painter 227 (`:88076-88084`).
//! - 88105 — Witch Doctor 228 (`:88099-88107`).
//! - 87928 — Guide 22 (`:87922-87930`).
//! Batch 13 (the mimic/skeleton-variant/Ice-Elemental/Pigron live arms):
//! - 88046 — Princess 663: captured by the town-pet arm (`:88046`, body
//!   `life <= 0` only), so a LIVE hit emits nothing; the `:88411-88419`
//!   dust-5 arm is unreachable (an earlier else-if matches 663 first).
//! - 88667 — Santa 453 (`:88661-88669`): ×50 dust 26.
//! - 88690 — the pirate group 269-276/281-286 (`:88684-88692`): ×50
//!   dust 26.
//! - 88730 — the DD2 skeleton group 277-280 (`:88724-88733`): ×100
//!   dust 174, post-spawn scale 1.1 + noGravity.
//! - 88751 — 341 (`:88744-88753`): ×50 dust 196 at (0,0).
//! - 89936 — the Mimics 85/629 (`:89921-89953`): ×50, the ai[3]
//!   selector (2 → 10, 3 → 37, else 7), (0,0).
//! - 88803 — 473-476 (`:88796-88805`): ×50 dust 31 at (0,0).
//! - 88824 — 169 (`:88818-88827`): ×50 dust 92, (0,0), scale 1.5,
//!   velocity ×1.5 + noGravity.
//! - 88844 — 170/180 (`:88838-88847`): ×50 dust 54, same shape.
//! - 88868 — 171 (`:88862-88871`): ×50 dust 16, same shape.
//! Batch 14 (the mummy/wraith/spore/serpent live arms):
//! - 88940 — the mummies 78/79/80/630 (`:88934-88943`): ×50 dust 31,
//!   (0,0), scale 1.5, velocity ×2 + noGravity.
//! - 88965 — 82/158/159/250/253 (`:88959-88968`): ×50 dust 54, (0,0),
//!   alpha 50, scale 1.5, velocity ×2 + noGravity.
//! - 88990 — 316/330 (`:88984-88992`): ×100 dust 192, alpha 100,
//!   (100,100,100,100), noGravity.
//! - 89009 — 662 (`:89003-89013`): ×100 dust 180 at (vx,vy), velocity
//!   ×2 + noGravity + scale 1.4.
//! - 89032 — 315 (`:89026-89035`): ×50 dust 54, the 88965 shape.
//! - 89059 — the FungiSpore group 254-261/634/635 (`:89053-89062`):
//!   ×50 dust 165, (0,0), alpha 50, scale 1.5, velocity ×2 + noGravity.
//! - 89105 — the Bone Serpent 39/40/41 (`:89099-89107`): ×50 dust 26.
//! - 89121/89125 — Cursed Skull 34 (`:89115-89128`): ×30 PAIRS at
//!   (-vx·0.2,-vy·0.2) — dust 15 alpha 100 scale 1.8 noLight noGravity
//!   ×1.3, then dust 26 scale 0.9 noLight ×1.3.
//! - 89150 — 289 (`:89144-89154`): ×30 dust 181, the 15-shape single.
//! Batch 15 (the pillar/confetti/Pumpkin-Moon live arms):
//! - 84693 — the lunar pillars 333-336 (`:84670-84694`): ×100 dust 4,
//!   alpha 150, the per-type tint.
//! - 84710 — 537 (`:84704-84711`): ×100 dust 32.
//! - 84732 — the confetti slime (type 1, ai[1]==1345, `:84723-84741`):
//!   the LIVE 10-dust burst (Next(139,143) type arg FIRST, scale
//!   ×(1+Next(-30,31)·0.01), vel.X += Next(-50,51)·0.05) + the 5 gore
//!   siblings' ARGUMENT/post-write draws (Next(276,283), Next(-20,21),
//!   Next(-50,51) each — the bodies are f10's LEGIT confetti window),
//!   BEFORE the gel loop.
//! - 84782 — 352 (`:84776-84784`): ×100 dust 67 noGravity.
//! - 84801 — 305-314 (`:84795-84802`): ×100 dust 194, scale 1.1.
//! - 84823 — Pumpking 327 (`:84817-84824`): ×100 dust 189, scale 1.1.
//! - 84844 — Mourning Wood 325 (`:84838-84845`): ×100 dust 191, 1.1.
//! - 84873 — 344 (`:84867-84874`): ×100 dust 196.
//! - 84898 — 326 (`:84892-84899`): ×100 dust 191, scale 1.1.
//! - 84915 — 304 (`:84909-84916`): ×100 dust 189, scale 1.3.
//! Batch 16 (the remaining simple live arms + the hook selector):
//! - 85503 — 122 (`:85497-85505`): ×50 dust 72, alpha 200, vel ×1.5.
//! - 85522 — Pixie 75 (`:85516-85523`): ×50 dust 55, alpha 200,
//!   this.color.
//! - 84932 — 302 (`:84926-84933`): ×100 dust 192, alpha 100, grey.
//! - 84950 — the Golem parts 245-249 (`:84944-84951`): ×100 dust 148.
//! - 85016 — 204 (`:85010-85017`): ×100 dust 4, alpha 100,
//!   (149,208,104).
//! - 85033 — 225 (`:85027-85034`): ×100 dust 4, alpha 100, blue.
//! - 85051 — 243 (`:85045-85052`): ×150 dust 161.
//! - 85384 — Toxic Sludge 141 (`:85378-85385`): ×100 dust 4,
//!   this.alpha, (210,230,140).
//! - 85364 — the Frost Legion 143/144/145 (`:85358-85366`): ×100 dust
//!   76 noGravity.
//! - 87173/87181 — the Plantera parts 262/263/264 (`:87165-87183`):
//!   ×100 — 262 above half life gates Next(3)!=0 → 166 else 167 (the
//!   draw ONLY when type==262 && life > lifeMax/2, integer half); the
//!   `:87175` type-265 arm is dead inside this group.
//! Batch 17 (the worm/demon/town-adjacent live arms):
//! - 86364 — the Truffle Worms 374/375 (`:86360-86369`): EVERY strike
//!   (no life gate), FLAT 6 dust 165, (0,0), alpha 50 scale 1.5,
//!   velocity ×2 + noGravity.
//! - 85321 — 154 (`:85315-85324`): ×50 dust 67 at (vx,vy), alpha 90,
//!   scale 1.5, noGravity + velocity ×0.2.
//! - 89748 — the Man Eaters 43/56 (`:89742-89750`): ×100 dust 40,
//!   this.alpha/color, scale 1.2.
//! - 89765 — 175 (`:89759-89767`): ×100 dust 40, same shape.
//! - 89782 — 48 (`:89776-89784`): ×100 dust 5.
//! - 89799 — the demons 62/66 (`:89793-89801`): ×100 dust 5.
//! - 87991 — Zoologist 633 (`:87985-87993`): ×100 dust 5.
//! - 88029 — Travelling Merchant 368 (`:88023-88031`): ×100 dust 5.
//! - 87681 — Tax Collector 441 (`:87675-87683`): ×100 dust 5.
//! - 87701 — 86 (`:87695-87703`): ×100 dust 5.
//! Batch 18 (the corruption/caster live arms):
//! - 87147 — 83/84/179 (`:87141-87149`): ×50 dust 31, (0,0), scale 1.5,
//!   noGravity (the LIVE arm has NO ×2 velocity — that's death-only).
//! - 87458 — 217/218/219 (`:87452-87459`): ×100 dust 18, NPC rows.
//! - 87543 — Clinger 101 (`:87537-87544`): ×100 dust 18, NPC rows.
//! - 87579 — the Seeker 98/99/100 (`:87573-87580`): ×100 dust 18, NPC
//!   rows.
//! - 87723 — 155 (`:87717-87725`): ×100 dust 5.
//! - 87741 — 329 (`:87735-87743`): ×100 dust 5.
//! - 87759 — 163/238 (`:87753-87760`): ×100 dust 18 (plain — NO NPC
//!   rows).
//! - 87779 — 164/165 (`:87773-87780`): ×100 dust 18, plain.
//! - 89613 — Goblin Summoner 471 (`:89607-89614`): ×100 dust 5.
//! - 89633 — 472 (`:89627-89639`): ×100 dust 5 + per-dust Next(3)!=0 →
//!   noGravity, then alpha 100 ALWAYS.
//! Batch 19 (the bound-NPC/corruption misc live arms):
//! - 87799 — 239/240 (`:87793-87800`): ×100 dust 5.
//! - 87819 — 236/237 (`:87813-87820`): ×100 dust 18, plain.
//! - 87839 — 241 (`:87833-87840`): ×100 dust 5.
//! - 87859 — 242 (`:87850-87857`): ×100 dust 5.
//! - 87876 — the bound trio + Wizard 105-108 (`:87870-87877`): ×100
//!   dust 5.
//! - 87908 — 123/124 (`:87902-87909`): ×100 dust 5.
//! - 87948 — 550 (`:87942-87949`): ×100 dust 5.
//! - 87968 — the Golfers 588/589 (`:87962-87969`): ×100 dust 5.
//! - 88125 — 229 (`:88119-88126`): ×100 dust 5.
//! - 88159 — 142 (`:88153-88160`): ×100 dust 5.
//! Batch 20 (the remaining town/misc live arms — ×100 dust 5):
//! - 88182 — 178 (`:88176-88183`).
//! - 88204 — the Stylists 353/354 (`:88198-88205`).
//! - 88228 — 37 (`:88222-88229`).
//! - 88248 — Clothier 54 (`:88242-88249`).
//! - 88268 — 160 (`:88262-88269`): ×100 dust 26 (NOT 5).
//! - 88434 — 209 (`:88428-88435`).
//! - 88454 — the pirates 212-216 (`:88448-88455`).
//! - 88507 — 220/221 (`:88503-88510`): ×50 dust 151, scale 0.7.
//! - 86613 — Vulture 61 (`:86607-86614`): ×100 dust 5.
//! - 86631 — 301 (`:86625-86632`): ×100 dust 5.
//! Batch 21 (the DD2 roster live arms — ×20):
//! - 82085 — 552-554 (`:82079-82086`): dust 5.
//! - 82116 — 561-563 (`:82110-82117`): dust 5.
//! - 82149 — 555-557 (`:82143-82150`): dust 5.
//! - 82182 — 551 (`:82172-82183`): dust 5 (the CheckProgress gate is
//!   draw-free).
//! - 82225 — 572/573 (`:82219-82226`): dust 5.
//! - 82250 — 574/575 (`:82244-82251`): dust 5.
//! - 82275 — 570/571 (`:82269-82276`): dust 5.
//! - 82298 — 568/569 (`:82292-82299`): dust 5.
//! - 82320 — 558-560 (`:82314-82321`): dust 5.
//! - 82353 — 566/567 (`:82347-82354`): dust 236.
//! (the same commit also lands 576/577 :83421 dust 273 + 564/565
//! :83458 + 578 :83487 dust 5 — the ×20 group's tail rows.)
//! Batch 22 (the DD2 boss/critter live arms):
//! - 83601/83608 — the Ogre 541 (`:83594-83616`): ×200 PAIRS of dust
//!   268, colour (222,108,48)×0.7 (XNA byte truncation → 155,75,33,178),
//!   noGravity, scale 1.5, fadeIn 0.7, velocity ×3.
//! - 83649/83656 — the Dark Mage 546 (`:83642-83664`): ×50 PAIRS, the
//!   (150,108,78)×0.7 tint (105,75,54,178), same writes.
//! - 81889 — 668 (`:81883-81890`): ×100 dust 5, scale 1.2.
//! - 81919/81923 — the Empress 636 (`:81911-81925`): ×100, the Next(2)
//!   selector BEFORE the spawn (0 → 67 else 69).
//! - 82789 — 690 (`:82785-82791`): EVERY strike, FLAT 10 dust 1, scale
//!   1.2.
//! - 82661 — 378 (`:82655-82662`): ×50 dust 7 at (0,0).
//! Batch 23 (the cultist/fairy live arms):
//! - 84113 — 379/438 (`:84107-84114`): the martian divisor
//!   `dmg/(lifeMax·50)`, dust 5.
//! - 84133 — the Cultist 439 (`:84127-84136`): ×100 dust 5, (0,0),
//!   scale 1.5, velocity ×1.5 + noGravity.
//! - 84186 — 454-459 (`:84180-84189`): ×50 dust 16, (0,0), scale 1.5,
//!   velocity ×1.5 + noGravity.
//! - 83756 — the fairies 583-585 (`:83737-83759`): ×50 dust 278
//!   NewDustDirect in the (num96+4) centre box, alpha 200,
//!   Color.Lerp(value, value2, NextFloat()) arg, scale 0.65, noGravity;
//!   the per-type HotPink/LightPink, LimeGreen/LightSeaGreen,
//!   RoyalBlue/LightBlue pairs.
//! - 82734 — 513-515 (`:82728-82735`): ×100 dust 250, NPC rows.
//! - 82753 — 510-512 (`:82747-82754`): ×100 dust 250, NPC rows.
//! - 82772 — 621-623 (`:82766-82773`): ×100 dust 5, NPC rows.
//! Batch 24 (the ×30/×20 critter groups):
//! - 85710 — 153 (`:85704-85711`): ×30 dust 5.
//! - 85729 — 177 (`:85723-85730`): ×30 dust 5.
//! - 85748 — 494/495 (`:85742-85749`): ×30 dust 5.
//! - 85766 — 496/497 (`:85760-85767`): ×30 dust 5.
//! - 85784 — 498-506 (`:85778-85785`): ×30 dust 5.
//! - 85848 — 611/689 (`:85842-85849`): ×30 dust 5.
//! - 85866 — 624 (`:85860-85867`): ×20 dust 5.
//! - 85885 — 628 (`:85879-85886`): ×20 dust 3.
//! - 85909 — 646-652 (`:85898-85910`): ×20, dust 86+(type-646) below
//!   652, else 138.
//! - 85933 — 639-645 (`:85921-85934`): ×20, dust 86+(type-639) below
//!   645, else 138.
//! Batch 25 (the critter ×20 groups):
//! - 85948 — the big critter group (`:85942-85949`, 46/55/67/74/102/
//!   224/230/297-300/303/337/538/540/587/610/614-617/625-627/615/
//!   671-675): ×20 dust 5.
//! - 86098 — 148/149/168/470 (`:86092-86099`): ×20 dust 5.
//! - 86134 — 361 (`:86128-86135`): ×20 dust 5.
//! - 86151 — 687 (`:86145-86152`): ×20 dust 16.
//! - 86165 — 685 (`:86159-86166`): ×20 dust 0.
//! - 86179 — 607 (`:86173-86180`): ×20 dust 45.
//! - 86196 — 688 (`:86190-86197`): ×20 dust 45.
//! - 86223 — the scorpions 366/367 (`:86217-86224`): ×20 dust 203.
//! - 86250 — the ducks 362-365 (`:86244-86251`): ×20 dust 5.
//! Batch 26 (the bird/holiday/antlion live arms):
//! - 86277 — the seagulls 602/603 (`:86271-86278`): ×20 dust 5.
//! - 86297 — the grebes 608/609 (`:86291-86298`): ×20 dust 5.
//! - 86318 — the Nutcrackers 348/349 (`:86312-86319`): ×20 dust 5.
//! - 86338 — Krampus 351 (`:86332-86339`): ×20 dust 5.
//! - 86358 — the Elf Archer 350 (`:86352-86359`): ×20 dust 5.
//! - 86377 — 47/57/58/464/465 (`:86371-86378`): ×20 dust 5.
//! - 86415 — 173/174/181/182/268 (`:86409-86416`): ×100 dust 5,
//!   this.alpha.
//! - 86510 — 157 (`:86504-86511`): ×100 dust 5.
//! - 86558 — the antlions 69/581/580/508/509 (`:86545-86559`): ×100
//!   dust 250.
//! - 86564 — the Larvae Antlion 582 (`:86549-86552`): ×30 dust 250
//!   (the num513 override).
//! Batch 27 (the remaining martian/saucer live arms):
//! - 84540 — the Scutlix 391 (`:84534-84541`): the martian divisor,
//!   dust 227.
//! - 84560 — the saucer parts 392-395 (`:84554-84563`): ×20 dust 228 at
//!   (-dir,-1), Centre-Lerp 0.25 + scale 0.5.
//! - 84598 — 482/483 (`:84592-84599`): the martian divisor, dust 240.
//! - 84622 — 631 (`:84616-84623`): the martian divisor, dust 1.
//! - 86519 — the Vile Spits 112/666 (`:86515-86532`): EVERY strike,
//!   FLAT 20 dust 18 at (0,0) y+2, alpha 100 scale 2; the post-spawn
//!   Next(2)==0 → scale ×0.6 + continue, else velocity ×1.4 +
//!   noGravity.
//! - 86904 — 343 (`:86898-86905`): ×100 dust 5.
//! - 86923 — 691 (`:86917-86924`): ×100 dust 5.
//! Batch 28 (the complex every-strike machines):
//! - 81822 — the Rainbow Slime 661 (`:81813-81836`): ×100 loop, the
//!   Next(5)==0 gate per iteration, hslToRgb(i/100%1,1,0.5)×0.5 colour
//!   arg, dust 267; position = Centre + NextVector2Circular(w,h) (TWO
//!   NextFloat draws), velocity = pos-Centre, noGravity, fadeIn
//!   0.6+NextFloat·0.7, scale 0.35; the CloneDust sibling (scale/2,
//!   fadeIn ×0.85, white×0.5) when the slot is not the sentinel.
//! - 81868 — 521 (`:81862-81871`): ×200 dust-228 NewDustDirect at
//!   (6·dir, vy), Transparent, scale 3, noGravity + velocity ×5.
//! - 84051/84058 — the Solar Flare 516 (`:84047-84062`): EVERY strike,
//!   FLAT 20 dust 6 at (2.5·dir,-2.5), velocity ×3, scale +=
//!   NextFloat; the Next(2)==0 → dust 259 noGravity sibling.
//! - 82018 — the Queen Slime minions 658-660 (`:81991-82023`): LIVE
//!   FLAT 7, dust 4 (659 → 243 default colour), (2·dir,-1), alpha 80,
//!   the per-type tint, post-spawn Next(3)!=0 → noGravity (the death
//!   40-count halves are g60's).
//! - 83073 — 667 (`:83047-83079`): LIVE FLAT 7 dust 10, alpha 80, scale
//!   1.1, the same gate; the LIVE 3-gore twin (`:83065-83070`) now
//!   EMITS: per iteration the NewGore 1218 kicks (Next(10,31) Y then
//!   Next(-20,21) X) FIRST, then the velocity OVERWRITE's Next(1,10) +
//!   Next(4) draws (×2 / −(2.5+…) — NOT the death arm's ×2.5 / −(3+…));
//!   the FIFTH hit-half site, g62 EMIT-AT-WIRING per e5 research/351 §4
//!   (the old "bodies f10's legit DD2 window" mislabel superseded).
//! - 83092 — 676 (`:83080-83102`): LIVE FLAT 8 dust 310, alpha 80,
//!   scale 1.1, the gate, then velocity ×1.5 + base.velocity·0.1.
//! Batch 29 (the Queen Slime herself + the crystal ring):
//! - 82999 — the Queen Slime 657 (`:82968-83012`): LIVE FLAT 12 dust 4,
//!   (2·dir,-1), alpha 50, the GetDustColor double-Lerp (TWO NextFloat
//!   draws: inner grey↔pink first, outer blue↔inner second,
//!   `NPC.cs:45675-45680`), A=150; velocity ×0.3 + base.velocity·0.3;
//!   Next(3)==0 → noGravity + scale ×1.2.
//! - 84089 — the Eternia Crystal 522 (`:84082-84097`): EVERY strike,
//!   the RotatedByRandom(π) spinning point (TWO NextDouble draws,
//!   Utils.cs:1777-1780), then FLAT 24 dust 66 in the 0×0 Centre box,
//!   position = Centre, velocity = spin.RotatedBy(2π·i/24) × (1.05,1)
//!   × (0.8+NextFloat·0.4) × 2, SkyBlue, noGravity, scale +=
//!   0.5+NextFloat.
//! RESOLVED (batch 33/34): the 519 oldPos trail (`:84063-84081`) and the
//! 402 oldPos trail (`:84666-84685`) ride the g60-adopted `Npc.old_pos`
//! ring now (`update_trails`'s mode-7 shift; both 519 and 402 map to
//! mode 7, `NPCID.cs:4769`). The 661/657 DEATH halves, the 371 bubble ring
//! (`:84239`), the 686/594 gore-only deaths and the daybreak prologue
//! (`:81735`) are g59/g60's death lane.
//! Batch 30 (the census tail — the last simple live rows):
//! - 89660 — 480 (`:89654-89661`): ×100 dust 5.
//! - 89680 — 185 (`:89674-89681`): ×100 dust 5.
//! - 89821 — the chain's final else 156 (`:89811-89822`): ×100 dust 5.
//! - 87244 — the Brain of Cthulhu 266 (`:87238-87245`): ×100 dust 5.
//! - 87265 — the Creeper 267 (`:87259-87266`): ×50 dust 5.
//! - 85754 — the gold critters (`NPCID.Sets.IsGoldCritter`,
//!   `NPCID.cs:4458`: 442-448/539/592/593/601/605/613/627,
//!   `:85748-85764`): FLAT 10, the Next(232,234) type arg per dust.
//! Batch 31 (the DD2 beast Direct bursts + the solar/critter tail):
//! - 82482 — 620 (`:82476-82485`): ×150 dust-5 NewDustDirect, velocity
//!   ×2.5, scale 1.7.
//! - 82508 — 619 (`:82502-82511`): ×150 Direct, velocity ×2.5, fadeIn
//!   1.7 (NOT scale).
//! - 82534 — 618 (`:82528-82537`): ×200 Direct, velocity ×2.5, scale 2
//!   (the death half's 2.5 is g60's).
//! - 82868 — the Solar Crawltipedes 412-414 (`:82862-82869`): ×50 dust
//!   241 (dir,-1), no child gate live.
//! - 83959 — 478 (`:83953-83961`): FLAT 10 dust 238, noGravity.
//! - 83981 — 466 (`:83975-83982`): ×100 dust 5.
//! - 84003 — 468 (`:83997-84004`): ×100 dust 5.
//! - 84025 — 469 (`:84019-84026`): ×100 dust 5.
//! - 84047 — 463 (`:84041-84048`): ×100 dust 5.
//! - 84069 — 461 (`:84063-84070`): ×100 dust 5.
//! Batch 32 (the final live census tail):
//! - 84091 — 462 (`:84085-84092`): ×100 dust 5.
//! - 84287 — 381 (`:84281-84288`): the martian divisor, dust 227.
//! - 87612 — the EoW segments 95/96/97 (`:87606-87613`): ×50 dust 5.
//! - 89173 — the Skeletron hands 35/36/68 (`:89167-89174`): ×100 dust
//!   26.
//! - 88648 — the Deerclops 694 (`:88641-88650`): NO dust — the LIVE
//!   arm's clamped `max(1,min(5,(int)(dmg/lifeMax·3)))` count × gore
//!   1008, 2 NextFloat per gore; batch 35 owns the BODIES (the f5
//!   hand-off).
//! Batch 33 (the unblocked oldPos trails — the g60 ring landed):
//! - 84072 — the SolarGoop 519 (`:84063-84081`): EVERY strike (a
//!   standalone if, NO life gate), the hitbox walks every 3rd oldPos
//!   slot (`+= 3`, (int) truncation, NO zero-break — an unfilled slot
//!   spawns at (0,0)), FLAT 5 per slot: the SelectRandom(6,259,158)
//!   Next(3) arg FIRST (Utils.cs:2620), (2.5·dir,-2.5), alpha 200,
//!   velocity ×2.4, scale += NextFloat. Mode census: 519→7, the SAME
//!   TrailingMode row as 402 (`NPCID.cs:4769`). TRAILCACHE WIDENING:
//!   the walk covers the RESIZED 20-slot ring (`NPCID.cs:4809`
//!   519→20) — 7 stride-3 groups (0,3,…,18), FLAT 35 spawns.
//! Batch 34 (the 402 LIVE hit arm — the death half is g60's :84687):
//! - 84659/84663/84676/84680 — the Stardust Worm Head 402 (`:84651-
//!   84686`): ×(dmg/lifeMax·3); per iteration the Next(3)==0 head 17
//!   (dir,-1, Transparent, scale 0.75) + Next(2)==0 head 229 noGravity,
//!   then EVERY oldPos slot draws Next(4); on ==0 a zero slot BREAKS
//!   (inside the gate — later slots draw nothing), else the same
//!   17/229 gated pair AT the slot (raw float position, no (int) cast).
//!   TRAILCACHE WIDENING: the walk covers the RESIZED 36-slot ring
//!   (`NPCID.cs:4809` 402→36) — up to 36 gate draws per iteration.
//! Batch 35 (the FOUR HIT-HALF gore bodies — the f5 FINAL receipt's
//! wiring hand-off, research/111: the 853-site wave-D recount = 849
//! death-half f5-owned + 4 hit-half g62's; d55's pushed window
//! :81660-81941 covers NONE of them, f10's copies are overrun-deleted
//! per g60 research/110 §12.8.3):
//! - 86532 — the WanderingEye 133 eye-pop latch (`:86529-86533`):
//!   `life < lifeMax*0.5f && localAI[0] == 0` → the latch write FIRST,
//!   then ONE gore 1 at position, velocity, Scale = 1f DEFAULT.
//!   The gate rides the capture (strike-time state); the STRIKE ENTRY
//!   writes `localAI[0] = 1` right after it (the C# `:86531` order —
//!   before the body the drain replays).
//! - 86947 — the PincushionZombie 186 gated gore 242 (`:86945-86948`):
//!   the Next(5)==0 gate was ALREADY consumed here (batch 1); the body
//!   now spawns INSIDE the gate, scale 1f default.
//! - 86951 — the MaggotZombie 632 gated gore 1217 (`:86949-86952`):
//!   the same shape, body 1217.
//! - 88648 — the Deerclops 694 LIVE clamped gore burst (`:88645-88649`,
//!   NO dust): max(1,min(5,(int)(dmg/lifeMax·3))) × gore 1008 at
//!   Centre + ((-w + (int)(w·NextFloat))·0.5, (-h + (int)(h·NextFloat))
//!   ·0.5), this.scale carried (f5's death twin :88654 shape).
//! The gore bodies draw through the verbatim `GorePool::new_gore`
//! (`tr_core::gore`, the S1-E-4 pool already on main) on the SAME
//! UpdateNPCs stream, C# statement order. The FIFTH hit-half site
//! (`:82045`, the 667 GoldenSlime live 3-gore twin — e5 research/351
//! §§3-4, the census correction 1299+5) is ALSO g62 EMIT-AT-WIRING:
//! the 3×2 NewGore kicks now spawn BEFORE each overwrite pair in C#
//! order (+6 draws). The OTHER hit-half gore sibling stays argument-
//! consumed here + body-owned by its lane: the confetti slime's 5
//! (`:84738`) = f10's LEGIT `party_slime_confetti` (its window
//! ≤ :85559) — its wiring strips the re-drawn dust AND the re-drawn
//! argument picks (g60 §12.4 precedent).
//! WRITTEN NOT RUN (code-only mode): the witnesses below are compiled
//! by the merge-verify wave, not executed here.

use glam::Vec2;
use tr_core::gore::GorePool;
use tr_core::particles::{Color, DustPool, SpawnCtx};
use tr_core::{UnifiedRandom, World};

use crate::npc::{Npc, NpcKind};

/// The strike-moment snapshot of one `HitEffect(hitDirection, num)` call
/// (`NPC.cs:82480`): every field the dust arms read, captured AFTER the
/// damage + knockback writes. `life <= 0` snapshots are kept in the
/// queue (the g59/g60 death lane reads the same capture shape) but the
/// LIVE replay below emits nothing for them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitDustSnapshot {
    /// `this.type` — the C# NPCID (via `NpcKind::cs_id`).
    pub npc_type: i32,
    /// `this.life` at the call (post-damage; the carrier mirror already
    /// landed, `NPC.cs:82361-82369`).
    pub life: i32,
    pub life_max: i32,
    /// The `dmg` argument — `StrikeNPC_Inner`'s final `num`.
    pub dmg: f64,
    pub hit_dir: i32,
    /// `base.position` / `base.width` / `base.height` (the C# ints).
    pub x: f32,
    pub y: f32,
    pub w: i32,
    pub h: i32,
    /// `base.Center` (the martian Lerp arms read it, `NPC.cs:84349`).
    pub cx: f32,
    pub cy: f32,
    /// `base.velocity` post-knockback (the FireImp/sphere arms read it).
    pub vx: f32,
    pub vy: f32,
    /// `this.alpha` / `this.color` / `this.scale` / `base.wet`.
    pub alpha: i32,
    pub color: Color,
    pub scale: f32,
    pub wet: bool,
    /// `this.ai[3]` — the Mimic's chest-type selector (`NPC.cs:89924-
    /// 89931`: 2 → dust 10, 3 → dust 37, else 7).
    pub ai3: f32,
    /// `this.ai[1]` — the confetti-slime gate (`NPC.cs:85834`: the
    /// type-1 slime with ai[1] == 1345 bursts confetti BEFORE its gel).
    pub ai1: f32,
    /// `this.oldPos` (`NPC.cs:6133`) — the trail ring the 519 SolarGoop
    /// arm walks (`:84066-84069`, every 3rd slot, no zero-break) and the
    /// 402 worm head's hit loop gates on (`:84666-84685`). Captured at
    /// strike time like every other field; `Npc::update_trails`'s mode-7
    /// shift fills it (`NPCID.cs:4769`: 402→7 AND 519→7). TRAILCACHE
    /// WIDENING: max-size storage (677's 60, `NPCID.cs:4809`) + the
    /// strike-time logical length below — the C# arms bound on
    /// `this.oldPos.Length`, the RESIZED length (`NPC.cs:8493-8501`).
    pub old_pos: [Vec2; 60],
    /// `this.oldPos.Length` at the strike — the kind's
    /// `TrailCacheLength` row (`NPCID.cs:4809`: 402→36, 519→20,
    /// default 10). Every trail loop bounds on THIS, not the storage:
    /// the 519 walk visits ceil(20/3) = 7 slot groups (0,3,…,18), the
    /// 402 gate walks all 36 slots per iteration.
    pub trail_len: usize,
    /// The 133 WanderingEye eye-pop latch FIRED on this strike
    /// (`NPC.cs:87664-87668`): computed at CAPTURE (strike-time state
    /// — `life < lifeMax*0.5f && localAI[0] == 0f`, the strike-time hp
    /// and latch); the STRIKE ENTRY applies `localAI[0] = 1` right
    /// after the capture (the C# write order, `:87666` — before the
    /// NewGore body the drain replays). Every other kind keeps false.
    pub eye_pop_latched: bool,
    /// `NPC.cs:82336-82339` — the 346 Santa-NK1 half-hp gore 517: the
    /// crossing `life >= lifeMax*0.5 && life - num < lifeMax*0.5` (double
    /// compares) on the PRE-strike life; the drain spawns one gore 517 at
    /// position/velocity before the dust arms.
    pub santa_half_hp_gore: bool,
}

impl HitDustSnapshot {
    /// Capture at the strike tail (the three `StrikeNPC` entry points'
    /// shared position — after the knockback and the bubble re-arm).
    pub fn capture(n: &Npc, dmg: i32, hit_dir: i32) -> Self {
        let (w, h) = n.size();
        let (cx, cy) = n.center();
        // `NPC.cs:82358-82363` — a carrier-linked segment's strike lands on
        // the carrier's pool and reads `Main.npc[realLife].life` BEFORE
        // `HitEffect` (`:82480`). The list-less paths (`Npc::hurt_inner` /
        // `Npc::hurt_from_projectile`) park the damage on `pending_pool_damage`
        // and only the later sim pool pass pays it + mirrors `life`/`lifeMax`,
        // so at capture time the segment's `hp` is still pre-hit: subtract the
        // parked damage to reconstruct the C# post-strike pool life.
        let (life, life_max) = if n.has_carrier() {
            (n.hp - n.pending_pool_damage, n.max_hp)
        } else {
            (n.hp, n.max_hp)
        };
        Self {
            npc_type: n.kind.cs_id() as i32,
            life,
            life_max,
            dmg: dmg as f64,
            hit_dir,
            x: n.x,
            y: n.y,
            w: w as i32,
            h: h as i32,
            cx,
            cy,
            vx: n.vx,
            vy: n.vy,
            alpha: n.alpha as i32,
            color: hit_color(n),
            scale: n.scale,
            wet: n.wet,
            ai3: n.ai[3],
            ai1: n.ai[1],
            old_pos: n.old_pos,
            trail_len: n.trail_len,
            // `:87664` — the latch gate reads STRIKE-time state: the
            // f32 casts verbatim (`(float)this.life < (float)this.lifeMax
            // * 0.5f`), the latch only when it is still 0.
            eye_pop_latched: n.kind.cs_id() == 133
                && n.hp > 0
                && (n.hp as f32) < (n.max_hp as f32) * 0.5
                && n.local_ai[0] == 0.0,
            // Post-strike `n.hp` + `dmg` reconstructs the C# pre-strike
            // `life` (`num` is the final damage, `NPC.cs:82336`).
            santa_half_hp_gore: n.kind.cs_id() == 346
                && ((n.hp as f64) + dmg as f64) >= (n.max_hp as f64) * 0.5
                && (n.hp as f64) < (n.max_hp as f64) * 0.5,
        }
    }
}

/// `this.color` for the ported kinds — the `SetDefaults` census seeds it from
/// the slime-variant rows (`NPC.cs:7685-7753` + `:8583`, `Npc::slime`'s
/// `variant.stats().color`), the MotherSlime's `:8975` and the unported 537's
/// `:15869`; every other kind keeps `this.color = default` (`NPC.cs:8526`,
/// XNA `default(Color)` = all-zero). The type-1 RUNTIME writes land on
/// [`Npc::color`] (`npc.rs`): the paint tint (`NPC.cs:61281`) and the `ai[1]`
/// morph rows (`:61285-61385`) lerp it in place (`npc_ai_slime.rs`), and the
/// hit arm reads it (`:85862`, `Dust.NewDust(..., this.color)`), so a
/// painted/morphed blue slime tints its gel dust with the live colour.
pub(crate) fn hit_color(n: &Npc) -> Color {
    match n.kind {
        NpcKind::Slime => {
            // `render/entities.rs:8912-8915`'s resolve: the live tint when a
            // runtime writer set it, else the variant's `SetDefaults` colour.
            let c = if n.color == [0, 0, 0, 0] {
                n.slime.stats().color
            } else {
                n.color
            };
            Color::new(c[0], c[1], c[2], c[3])
        }
        // `NPC.cs:8975` — the MotherSlime's own row.
        NpcKind::MotherSlime => Color::new(0, 0, 0, 50),
        _ => Color::default(),
    }
}

/// `Main.hslToRgb`-free helper: `Color.Lerp` (MonoGame float lerp + the
/// truncating byte cast, the dust_table convention).
fn lerp_color(a: Color, b: Color, t: f32) -> Color {
    let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color::new(ch(a.r, b.r), ch(a.g, b.g), ch(a.b, b.b), ch(a.a, b.a))
}

/// `NPC.AI_121_QueenSlime_GetDustColor` (`NPC.cs:45675-45680`):
/// `Lerp((0,160,255), Lerp((200,200,200), (255,80,255), NextFloat()),
/// NextFloat())` — the INNER lerp's draw rides FIRST (argument
/// evaluation), then the outer's.
fn queen_slime_dust_color(rng: &mut UnifiedRandom) -> Color {
    let inner_t = rng.next_float();
    let outer_t = rng.next_float();
    let inner = lerp_color(Color::new(200, 200, 200, 255), Color::new(255, 80, 255, 255), inner_t);
    lerp_color(Color::new(0, 160, 255, 255), inner, outer_t)
}

/// The C# live-loop bound: `for (int i = 0; (double)i < dmg /
/// (double)lifeMax * mult; i++)` — f64 division FIRST, then the ×mult,
/// counted exactly as the `for` runs it (the spore-plan precedent,
/// `npc_ai_style50.rs`).
fn hit_count(dmg: f64, life_max: i32, mult: f64) -> u32 {
    let bound = dmg / life_max as f64 * mult;
    let mut count = 0u32;
    while (count as f64) < bound {
        count += 1;
    }
    count
}

/// One `Dust.NewDust(base.position, width, height, Type, hitDirection,
/// -1f)`-shaped spawn (the common live-arm body). Post-spawn writes are
/// the caller's; the sentinel takes them like the C#.
#[allow(clippy::too_many_arguments)]
fn live_dust(
    s: &HitDustSnapshot,
    dust_type: i32,
    speed_x: f32,
    speed_y: f32,
    alpha: i32,
    color: Color,
    scale: f32,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    ctx: &SpawnCtx,
    world: &World,
) -> usize {
    dust.new_dust(
        rng,
        ctx,
        world,
        Vec2::new(s.x, s.y),
        s.w,
        s.h,
        dust_type,
        speed_x,
        speed_y,
        alpha,
        color,
        scale,
    )
}

/// Replay one captured strike's LIVE dust arm on the caller's stream.
/// The arm match mirrors the C# chain's exclusivity: every ported type
/// belongs to exactly one arm (the giant `else if` chain, `NPC.cs:85560-
/// 89832`, plus the standalone slime `if` at `:84721`), so a per-type
/// match is faithful. Types outside the ledger emit nothing — their
/// arms land with the later g62 batches or the g59/g60 death lane.
/// The FIVE hit-half gore bodies (batch 35: `:86532`/`:86947`/`:86951`/
/// `:88648`, plus `:82045` the 667 live 3-gore twin — e5 research/351
/// §4) spawn through the verbatim `GorePool::new_gore` on the
/// SAME stream, C# statement order (the f5 research/111 hand-off).
pub fn replay_hit_dust(
    s: &HitDustSnapshot,
    rng: &mut UnifiedRandom,
    dust: &mut DustPool,
    gore: &mut GorePool,
    ctx: &SpawnCtx,
    world: &World,
) {
    let dir = s.hit_dir as f32;
    // `NPC.cs:82336-82339` — 346 Santa-NK1: ONE gore 517 at position with
    // the strike velocity on the half-hp crossing, before the HitEffect
    // dust (`:82480`).
    if s.santa_half_hp_gore {
        gore.new_gore(rng, world, Vec2::new(s.x, s.y), Vec2::new(s.vx, s.vy), 517, 1.0);
    }
    // `:90780-90807`/`:90948-90961` — the three spheres: EVERY strike
    // (live or dead — the arms carry NO life gate, so the killing blow's
    // HitEffect still bursts; they are strike arms, not death-event
    // arms). 20 pairs at the reflected velocity; the Item10 cues
    // (`:90782`/`:90796`/`:90950`) are c13's sound lane. Pair shape:
    // first noGravity ×2 at scale A, second ×2 at scale B.
    let sphere = match s.npc_type {
        25 => Some((6, 2.0, 1.0)),    // `:90785`/`:90789`
        33 => Some((172, 1.2, 0.6)),  // `:90799`/`:90803`
        30 | 665 => Some((27, 2.0, 1.0)), // `:90953`/`:90957`
        _ => None,
    };
    if let Some((dust_type, scale_a, scale_b)) = sphere {
        for _ in 0..20 {
            let idx = live_dust(
                s, dust_type, -s.vx * 0.2, -s.vy * 0.2, 100, Color::default(), scale_a,
                rng, dust, ctx, world,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 2.0;
            let idx = live_dust(
                s, dust_type, -s.vx * 0.2, -s.vy * 0.2, 100, Color::default(), scale_b,
                rng, dust, ctx, world,
            );
            dust.slot_mut(idx).velocity *= 2.0;
        }
        return;
    }
    // `:86360-86369` — the Truffle Worms: EVERY strike (no life gate),
    // FLAT 6 dust 165, (0,0), alpha 50 scale 1.5, velocity ×2 +
    // noGravity.
    if s.npc_type == 374 || s.npc_type == 375 {
        for _ in 0..6 {
            let idx = live_dust(s, 165, 0.0, 0.0, 50, Color::default(), 1.5, rng, dust, ctx, world);
            let d = dust.slot_mut(idx);
            d.velocity *= 2.0;
            d.no_gravity = true;
        }
        return;
    }
    // `:82785-82791` — 690: EVERY strike, FLAT 10 dust 1, (dir,-1),
    // scale 1.2.
    if s.npc_type == 690 {
        for _ in 0..10 {
            live_dust(s, 1, dir, -1.0, 0, Color::default(), 1.2, rng, dust, ctx, world);
        }
        return;
    }
    // `:86515-86532` — the Vile Spits: EVERY strike, FLAT 20 dust 18 at
    // (x, y+2), (0,0), alpha 100 scale 2; the post-spawn Next(2): 0 →
    // scale ×0.6 + continue, else velocity ×1.4 + noGravity.
    if s.npc_type == 112 || s.npc_type == 666 {
        for _ in 0..20 {
            let idx = dust.new_dust(
                rng, ctx, world, Vec2::new(s.x, s.y + 2.0), s.w, s.h, 18,
                0.0, 0.0, 100, Color::default(), 2.0,
            );
            let d = dust.slot_mut(idx);
            if rng.next_max(2) == 0 {
                d.scale *= 0.6; // `:86523`
                continue; // `:86524`
            }
            d.velocity *= 1.4; // `:86528`
            d.no_gravity = true; // `:86529`
        }
        return;
    }
    // `:84047-84062` — the Solar Flare: EVERY strike, FLAT 20 dust 6 at
    // (2.5·dir, -2.5), velocity ×3, scale += NextFloat; the Next(2)==0
    // sibling spawns dust 259 noGravity.
    if s.npc_type == 516 {
        for _ in 0..20 {
            let idx = live_dust(s, 6, 2.5 * dir, -2.5, 0, Color::default(), 1.0, rng, dust, ctx, world);
            let d = dust.slot_mut(idx);
            d.velocity *= 3.0; // `:84053`
            d.scale += rng.next_float(); // `:84055`
            if rng.next_max(2) == 0 {
                // `:84058` — the sibling's own internals roll.
                let sib = live_dust(s, 259, 2.5 * dir, -2.5, 0, Color::default(), 1.0, rng, dust, ctx, world);
                dust.slot_mut(sib).no_gravity = true; // `:84059`
            }
        }
        return;
    }
    // `:84063-84081` — the SolarGoop 519: EVERY strike (a standalone if,
    // NO life gate). The hitbox walks every 3rd oldPos slot (`+= 3` over
    // `oldPos.Length` — the RESIZED 20, `NPCID.cs:4809` 519→20, so
    // slots 0,3,6,9,12,15,18: FLAT 7 groups × 5 = 35 spawns), X/Y take
    // the C# `(int)` truncation of the slot; NO zero-break — an unfilled
    // slot spawns at (0,0) exactly like the C#. Per slot FLAT 5: the
    // Type argument's SelectRandom (6, 259, 158) draws Next(3) FIRST
    // (Utils.cs:2620), then the spawn at hitbox2.TopLeft() with
    // (2.5·dir, -2.5), alpha 200, velocity ×2.4, scale += NextFloat.
    if s.npc_type == 519 {
        for slot_idx in (0..s.trail_len).step_by(3) {
            let slot = s.old_pos[slot_idx];
            // `:84068-84069` — `hitbox2.X = (int)oldPos[i].X` (truncate).
            let pos = Vec2::new(slot.x as i32 as f32, slot.y as i32 as f32);
            for _ in 0..5 {
                // `:84072` — the Type argument draw rides FIRST.
                let t = [6, 259, 158][rng.next_max(3) as usize];
                let idx = dust.new_dust(
                    rng, ctx, world, pos, s.w, s.h, t,
                    2.5 * dir, -2.5, 0, Color::default(), 1.0,
                );
                let d = dust.slot_mut(idx);
                d.alpha = 200; // `:84074`
                d.velocity *= 2.4; // `:84076`
                d.scale += rng.next_float(); // `:84078`
            }
        }
        return;
    }
    // `:83013-83102` — the Queen Slime minion trio + 667 + 676: the
    // LIVE halves (FLAT 7/7/8, alpha 80, the post-spawn Next(3)!=0 →
    // noGravity). The death halves' 40-count bursts are g60's lane, so
    // this block gates on life > 0 (unlike the life-independent sphere/
    // flare arms above). 667's LIVE 3-gore twin EMITS here (`:83065-
    // 83070` — the FIFTH hit-half site, g62 EMIT-AT-WIRING per e5
    // research/351 §4): kicks + overwrite BEFORE the dust loop.
    if s.life > 0 && matches!(s.npc_type, 658..=660 | 667 | 676) {
        let (count, t, tint, sc) = match s.npc_type {
            658 => (7, 4, Color::new(78, 136, 255, 150), 1.0),
            659 => (7, 243, Color::default(), 1.0),
            660 => (7, 4, Color::new(150, 100, 200, 150), 1.0),
            667 => (7, 10, Color::default(), 1.1),
            _ => (8, 310, Color::default(), 1.1), // 676
        };
        if s.npc_type == 667 {
            // `:83065-83070` — the FIFTH hit-half site (e5 research/351
            // §§3-4, g62 EMIT-AT-WIRING). Per iteration the C# order:
            // `:83067` NewGore((position.X, Center.Y - 10f), Zero, 1218)
            // draws the 2 pool kicks FIRST (Next(10,31) Y then
            // Next(-20,21) X, Gore.cs:1401-1402; Scale = 1f default),
            // THEN `:83068` OVERWRITES the slot velocity, its
            // Next(1,10) then Next(4) consumed in argument order
            // (×2 / −(2.5+…) — NOT the death arm's ×2.5 / −(3+…)).
            for _ in 0..3 {
                let idx = gore.new_gore(
                    rng, world, Vec2::new(s.x, s.cy - 10.0), Vec2::ZERO, 1218, 1.0,
                ); // `:83067`
                let x = rng.next_range(1, 10) as f32 * 0.3 * 2.0 * dir;
                let y = 0.0 - (2.5 + rng.next_max(4) as f32 * 0.3);
                gore.slot_mut(idx).velocity = Vec2::new(x, y); // `:83068`
            }
        }
        for _ in 0..count {
            let idx = live_dust(s, t, 2.0 * dir, -1.0, 80, tint, sc, rng, dust, ctx, world);
            let d = dust.slot_mut(idx);
            if rng.next_max(3) != 0 {
                d.no_gravity = true; // `:83040-83043` etc.
            }
            if s.npc_type == 676 {
                d.velocity *= 1.5; // `:83098`
                d.velocity += Vec2::new(s.vx, s.vy) * 0.1; // `:83100`
            }
        }
        return;
    }
    // `:84082-84097` — the Eternia Crystal's ring: EVERY strike. The
    // spinning point's RotatedByRandom(π) draws TWO NextDoubles (left
    // operand first, Utils.cs:1777-1780); then FLAT 24 dust 66 in the
    // 0×0 Centre box, position = Centre, the per-i rotated velocity,
    // SkyBlue, noGravity, scale += 0.5 + NextFloat.
    if s.npc_type == 522 {
        // `NPC.cs:84084` — the literal is the FLOAT π widened to double.
        let max = 3.1415927410125732;
        let angle = rng.next_double() * max - rng.next_double() * max;
        let spin = crate::bow_launch::rotated_by(Vec2::new(0.0, -3.0), angle);
        for i in 0..24u32 {
            let idx = dust.new_dust(
                rng, ctx, world, Vec2::new(s.cx, s.cy), 0, 0, 66,
                0.0, 0.0, 0, Color::TRANSPARENT, 1.0,
            );
            let d = dust.slot_mut(idx);
            d.position = Vec2::new(s.cx, s.cy); // `:84090`
            // `:84091` — RotatedBy((float)(π·2·i/24)).
            let a = (std::f32::consts::PI * 2.0 * i as f32 / 24.0) as f64;
            let v = crate::bow_launch::rotated_by(spin, a);
            let f = 0.8 + rng.next_float() * 0.4;
            d.velocity = v * Vec2::new(1.05, 1.0) * f * 2.0;
            d.color = Color::new(135, 206, 235, 255); // Color.SkyBlue `:84092`
            d.no_gravity = true; // `:84093`
            d.scale += 0.5 + rng.next_float(); // `:84095`
        }
        return;
    }
    // `:82968-83012` — the Queen Slime's LIVE shimmer: FLAT 12 dust 4,
    // (2·dir,-1), alpha 50, the GetDustColor double-Lerp (A=150),
    // velocity ×0.3 + base.velocity·0.3, Next(3)==0 → noGravity +
    // scale ×1.2. The death half's 150-count burst is g60's.
    if s.npc_type == 657 && s.life > 0 {
        for _ in 0..12 {
            let mut tint = queen_slime_dust_color(rng);
            tint.a = 150; // `:82998`
            let idx = live_dust(s, 4, 2.0 * dir, -1.0, 50, tint, 1.0, rng, dust, ctx, world);
            let d = dust.slot_mut(idx);
            d.velocity *= 0.3; // `:83001`
            d.velocity += Vec2::new(s.vx, s.vy) * 0.3; // `:83003`
            if rng.next_max(3) == 0 {
                d.no_gravity = true; // `:83006`
                d.scale *= 1.2; // `:83008`
            }
        }
        return;
    }
    // `NPC.cs:82849-82874` — the Prismatic Lacewing (661)'s DEATH half
    // (the live `661 =>` arm below sits under the `life > 0` gate): 100
    // iterations, the Next(5)==0 gate, the same hsl tint / circular
    // re-anchor / CloneDust sibling, but velocity ×0.6 (`:82859`) and the
    // wider fade-in 0.7 + NextFloat·1.1 (`:82861`).
    if s.npc_type == 661 && s.life <= 0 {
        for i in 0..100u32 {
            if rng.next_max(5) == 0 {
                let hsl = tr_core::tile_light::hsl_to_rgb(i as f32 / 100.0 % 1.0, 1.0, 0.5);
                let tint = Color::new(
                    (hsl[0] * 255.0 * 0.5) as u8,
                    (hsl[1] * 255.0 * 0.5) as u8,
                    (hsl[2] * 255.0 * 0.5) as u8,
                    (255.0 * 0.5) as u8,
                );
                let idx = live_dust(s, 267, 0.0, 0.0, 0, tint, 1.0, rng, dust, ctx, world);
                let angle = (std::f32::consts::TAU * rng.next_float()) as f64;
                let unit = Vec2::new(angle.cos() as f32, angle.sin() as f32);
                let circ = unit * Vec2::new(s.w as f32, s.h as f32) * rng.next_float();
                let d = dust.slot_mut(idx);
                d.position = Vec2::new(s.cx + circ.x, s.cy + circ.y);
                d.velocity = (d.position - Vec2::new(s.cx, s.cy)) * 0.6; // `:82859`
                d.no_gravity = true; // `:82860`
                d.fade_in = 0.7 + rng.next_float() * 1.1; // `:82861`
                d.scale = 0.35; // `:82862`
                if idx != 6000 {
                    let sib = dust.clone_dust(rng, ctx, world, idx);
                    let sd = dust.slot_mut(sib);
                    sd.scale /= 2.0;
                    sd.fade_in *= 0.85;
                    sd.color = Color::new(127, 127, 127, 127); // white ×0.5
                }
            }
        }
        return;
    }
    // `NPC.cs:82888-82897` — 521's DEATH half: FLAT 200× dust-228
    // NewDustDirect at (6·dir, vy), Transparent, scale 3, noGravity ×5.
    if s.npc_type == 521 && s.life <= 0 {
        for _ in 0..200 {
            let idx = dust.new_dust_direct(
                rng, ctx, world, Vec2::new(s.x, s.y), s.w, s.h, 228,
                6.0 * dir, s.vy, 0, Color::TRANSPARENT, 3.0,
            );
            let d = dust.slot_mut(idx);
            d.no_gravity = true; // `:82893`
            d.velocity *= 5.0; // `:82895`
        }
        return;
    }
    // The LIVE lane's gate: every remaining arm sits under `if (this.life
    // > 0)` and RETURNS; the death halves are g59/g60's.
    if s.life <= 0 {
        return;
    }
    // `:85748-85764` — the gold critters (`NPCID.Sets.IsGoldCritter`,
    // `NPCID.cs:4458`): a STANDALONE if that runs BEFORE the giant
    // else-if chain — FLAT 10, the Next(232,234) type argument draws
    // before each spawn. Type 627 ALSO sits in the chain's `:87075`
    // group, so it falls through (both arms fire, gold first); every
    // other gold type has no chain arm and returns.
    if matches!(s.npc_type, 442..=448 | 539 | 592 | 593 | 601 | 605 | 613 | 627) {
        for _ in 0..10 {
            let t = rng.next_range(232, 234);
            live_dust(s, t, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
        }
        if s.npc_type != 627 {
            return;
        }
    }
    match s.npc_type {
        // `:85832-85890` — the slime family (1/16/71/244/535).
        1 | 16 | 71 | 244 | 535 => {
            // `:85834-85856` — the confetti slime's burst rides BEFORE
            // the gel loop (live num314 = 5 → 10 dusts + 5 gore siblings).
            if s.npc_type == 1 && s.ai1 == 1345.0 {
                for _ in 0..10 {
                    // `:85843` — the Type argument draws FIRST.
                    let t = rng.next_range(139, 143);
                    let idx = live_dust(s, t, 0.0, -10.0, 0, Color::default(), 1.2, rng, dust, ctx, world);
                    let d = dust.slot_mut(idx);
                    d.scale *= 1.0 + rng.next_range(-30, 31) as f32 * 0.01; // `:85846`
                    d.velocity.x += rng.next_range(-50, 51) as f32 * 0.05; // `:85847`
                }
                // `:85849-85856` - the 5 gore siblings: the ARGUMENT
                // draw (Next(276,283)) + the two post-write draws ride
                // here in order, and the NewGore bodies are EMITTED here
                // on the strike lane too (W7 lane12 B4: the old comment
                // deferred them to f10's `party_slime_confetti`, which
                // only the DEATH pass reaches, so a living confetti
                // slime's 5 bodies and their pool kicks were lost).
                for _ in 0..5 {
                    let ty = rng.next_range(276, 283); // `:85851`
                    let idx = gore.new_gore(
                        rng,
                        world,
                        Vec2::new(s.x, s.y),
                        Vec2::new(0.0, -10.0),
                        ty,
                        1.0,
                    );
                    let g = gore.slot_mut(idx);
                    g.scale *= 1.0 + rng.next_range(-20, 21) as f32 * 0.01; // `:85854`
                    g.velocity.x += rng.next_range(-50, 51) as f32 * 0.05; // `:85855`
                }
            }
            // `:85860-85863` — ×100 dust 4, this.alpha, this.color.
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 4, dir, -1.0, s.alpha, s.color, 1.0, rng, dust, ctx, world);
            }
        }
        // `:87584-87592` — the demon-eye family.
        2 | 190 | 191 | 192 | 193 | 194 | 317 | 318 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:88072-88102` — the zombie/critter group.
        430..=436 | 590 | 591 | 3 | 52 | 53 | 536 | 104 | 109 | 331 | 332 | 132 | 161
        | 162 | 186 | 187 | 188 | 189 | 200 | 223 | 251 | 319 | 320 | 321 | 632 => {
            // `:88076-88079` — ×100 dust 5.
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
            // `:88080-88082` — the PincushionZombie's gore gate: the
            // Next(5) ALWAYS draws for 186; on ==0 the body 242 spawns
            // (batch 35 — the f5 hand-off, scale 1f DEFAULT).
            if s.npc_type == 186 && rng.next_max(5) == 0 {
                gore.new_gore(rng, world, Vec2::new(s.x, s.y), Vec2::new(s.vx, s.vy), 242, 1.0); // `:88082`
            }
            // `:88084-88086` — the same gate for 632, body 1217.
            if s.npc_type == 632 && rng.next_max(5) == 0 {
                gore.new_gore(rng, world, Vec2::new(s.x, s.y), Vec2::new(s.vx, s.vy), 1217, 1.0); // `:88086`
            }
            // `:88088-88094` — the SlimedZombie's extra ×200 blue gel,
            // height 24 (NOT base.height).
            if s.npc_type == 187 {
                for _ in 0..hit_count(s.dmg, s.life_max, 200.0) {
                    dust.new_dust(
                        rng, ctx, world, Vec2::new(s.x, s.y), s.w, 24, 4, dir, -1.0,
                        125, Color::new(0, 80, 255, 100), 1.0,
                    );
                }
            }
            // `:88095-88101` — the zombie goldfish pair's dry triple.
            if (s.npc_type == 590 || s.npc_type == 591) && !s.wet {
                for _ in 0..3 {
                    dust.new_dust(
                        rng, ctx, world, Vec2::new(s.x, s.y), s.w, 24, 6, dir, -1.0,
                        125, Color::new(0, 80, 255, 100), 1.0,
                    );
                }
            }
        }
        // `:86930-86938` — the bat group.
        49 | 51 | 93 | 150 | 152 | 226 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 30.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:89675-89683` — the skeleton group (the full C# list).
        21 | 31 | 294 | 295 | 296 | 32 | 44 | 45 | 77 | 110 | 167 | 197 | 201 | 202
        | 203 | 287 | 291 | 292 | 293 | 322..=324 | 481 | 449..=452 | 693 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 26, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:90808-90816` — the goblin group.
        26 | 27 | 28 | 29 | 73 | 111 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:88648-88656` — the Eater-of-Souls group.
        6 | 94 | 166 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, s.alpha, s.color, s.scale, rng, dust, ctx, world);
            }
        }
        // `:90962-90970` — the hornet group.
        42 | 176 | 205 | 231..=235 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, s.alpha, s.color, s.scale, rng, dust, ctx, world);
            }
        }
        // `:85409-85417` — the Crimslime's live crimson gel (the death
        // half's ×2 velocity is g59/g60's).
        183 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 136, 0.0, 0.0, s.alpha, s.color, 1.0, rng, dust, ctx, world);
            }
        }
        // `:85427-85435` — the CorruptSlime pair (81/121).
        81 | 121 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 14, 0.0, 0.0, s.alpha, s.color, 1.0, rng, dust, ctx, world);
            }
        }
        // `:85478-85487` — the hallow trio (120/137/138): ×50 dust 71,
        // alpha 200, post-spawn velocity ×1.5.
        120 | 137 | 138 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 71, 0.0, 0.0, 200, Color::default(), 1.0, rng, dust, ctx, world);
                dust.slot_mut(idx).velocity *= 1.5; // `:85485`
            }
        }
        // `:85337-85347` — the IceSlime/UmbrellaSlime pair: ×50 PAIRS,
        // dust 76 noGravity then dust 4 with the frost tint alpha 100.
        147 | 184 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 76, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                dust.slot_mut(idx).no_gravity = true; // `:85344`
                live_dust(
                    s, 4, dir, -1.0, 100, Color::new(97, 200, 255, 100), 1.0,
                    rng, dust, ctx, world,
                ); // `:85345`
            }
        }
        // `:85534-85551` — the jellyfish trio: ×50 dust 4, the per-type
        // tint (`:85536-85544`).
        63 | 64 | 103 => {
            let tint = match s.npc_type {
                64 => Color::new(225, 70, 140, 100),
                103 => Color::new(70, 225, 140, 100),
                _ => Color::new(50, 120, 255, 100),
            };
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 4, dir, -1.0, 0, tint, 1.0, rng, dust, ctx, world);
            }
        }
        // `:85562-85575` — LavaSlime/Hellbat/SpikedJungleSlime: ×80 dust
        // 6 at (2·dir, -1), this.alpha, scale 1.5; the per-dust Next(8)
        // rides AFTER the spawn internals (`:85569`), != 0 → noGravity.
        // The death half's lava-tile write (`:85584-85668`) is g59/g60's.
        59 | 60 | 151 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 80.0) {
                let idx = live_dust(
                    s, 6, 2.0 * dir, -1.0, s.alpha, Color::default(), 1.5,
                    rng, dust, ctx, world,
                );
                if rng.next_max(8) != 0 {
                    dust.slot_mut(idx).no_gravity = true; // `:85571`
                }
            }
        }
        // `:85670-85679` — King Slime's live gel: ×300 dust 4, alpha 175,
        // the blue tint (the death half's minion batch is g60's).
        50 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 300.0) {
                live_dust(
                    s, 4, dir, -1.0, 175, Color::new(0, 80, 255, 100), 1.0,
                    rng, dust, ctx, world,
                );
            }
        }
        // `:89470-89485` — Meteor Head: ×100, the Next(2) selector
        // BEFORE the spawn (0 → dust 6, else 25), then the dust-6
        // velocity pair (alpha 100, scale 2, noGravity). The death
        // halves' second 50-loop is g60's.
        23 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let mut t = 25;
                if rng.next_max(2) == 0 {
                    t = 6; // `:89477-89480`
                }
                live_dust(s, t, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world); // `:89481`
                let idx = live_dust(
                    s, 6, s.vx * 0.2, s.vy * 0.2, 100, Color::default(), 2.0,
                    rng, dust, ctx, world,
                ); // `:89482`
                dust.slot_mut(idx).no_gravity = true; // `:89483`
            }
        }
        // `:89503-89512` — Fire Imp: ×100 dust 6 at the NPC's own
        // velocity, alpha 100 scale 2.5 noGravity.
        24 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(
                    s, 6, s.vx, s.vy, 100, Color::default(), 2.5,
                    rng, dust, ctx, world,
                );
                dust.slot_mut(idx).no_gravity = true; // `:89510`
            }
        }
        // `:84258-84266` — Duke Fishron's live blood (the death half's
        // 150-loop + the six centre gores are g60's).
        370 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:84207-84215` — the Sharkrons' live blood (the death half's
        // 75-dust centre burst is g60's).
        372 | 373 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:86521-86534` — the Wandering Eye: ×100 dust 5, then the
        // half-life eye-pop latch (`:86529-86533`, batch 35 — the g60f
        // hand-off after the f10-overrun delete): the gate reads the
        // STRIKE-time latch flag (capture computed it; the drain wrote
        // `localAI[0] = 1` before this replay), ONE gore 1 at position,
        // velocity, scale 1f DEFAULT — zero argument draws.
        133 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
            if s.eye_pop_latched {
                gore.new_gore(rng, world, Vec2::new(s.x, s.y), Vec2::new(s.vx, s.vy), 1, 1.0); // `:86532`
            }
        }
        // `:87275-87284` — the Eye of Cthulhu group (4/126/125 — the
        // twins share the EoC blood arm): ×100 dust 5. The death half's
        // 150-loop + the gore argument pairs are g60/d55's.
        4 | 126 | 125 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:87341-87350` — the Servant of Cthulhu: ×50 dust 5.
        5 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:87590-87599` — the Giant Worm segments: ×50 dust 5.
        10 | 11 | 12 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:87556-87565` — the Devourer segments: ×100 dust 18, the
        // NPC's alpha/color/scale.
        7 | 8 | 9 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, s.alpha, s.color, s.scale, rng, dust, ctx, world);
            }
        }
        // `:87622-87631` — the Eater of Worlds segments: ×100 dust 18.
        13 | 14 | 15 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, s.alpha, s.color, s.scale, rng, dust, ctx, world);
            }
        }
        // `:88909-88919` — the Wyvern segments: ×50 dust 16 at (0,0),
        // scale 1.5, post-spawn velocity ×1.5 + noGravity (the death
        // half's ×2 + the Next(1,4) gore batch are g60/d55's).
        87..=92 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 16, 0.0, 0.0, 0, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.5; // `:88916`
                d.no_gravity = true; // `:88917`
            }
        }
        // `:87358-87366` — the Wall of Flesh + Eye: FLAT 20 dust 5 (no
        // dmg bound). The killing blow's every-segment fan
        // (`:82470-82476`) is g60's death lane.
        113 | 114 => {
            for _ in 0..20 {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:87410-87418` — the Hungry: FLAT 5 dust 5.
        115 | 116 => {
            for _ in 0..5 {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:87436-87444` — the Leech segments: FLAT 5 dust 5.
        117..=119 => {
            for _ in 0..5 {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:87481-87489` — Queen Bee: ×100 dust 18, alpha/color/scale.
        222 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, s.alpha, s.color, s.scale, rng, dust, ctx, world);
            }
        }
        // `:84302-84468` — the martian grunts' dust 227: the bound is
        // `dmg / (lifeMax * 50)` (the C# `(double)(this.lifeMax * 50)` —
        // the ×50 sits INSIDE the divisor, unlike the ×mult arms).
        382 | 390 | 383 | 385 | 386 | 389 => {
            let bound = s.dmg / (s.life_max * 50) as f64;
            let mut count = 0u32;
            while (count as f64) < bound {
                live_dust(s, 227, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                count += 1;
            }
        }
        // `:84342-84351`/`:84402-84411`/`:84425-84434` — the ForceBubble
        // (×50), the Tesla Turret and the Walker (×20): dust 226 at
        // (-dir, -1), post-spawn position Lerp toward Centre 0.25 +
        // scale 0.5 (the XNA float lerp, per axis).
        384 | 387 | 520 => {
            let mult = if s.npc_type == 384 { 50.0 } else { 20.0 };
            for _ in 0..hit_count(s.dmg, s.life_max, mult) {
                let idx = live_dust(s, 226, -dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.position.x += (s.cx - d.position.x) * 0.25; // `:84349`
                d.position.y += (s.cy - d.position.y) * 0.25;
                d.scale = 0.5; // `:84350`
            }
        }
        // `:84470-84479`/`:84502-84511` — the Martian Drone 388 and the
        // Martian Probe 399 reuse the SAME dust-226 Lerp shape as the
        // ForceBubble/Turret/Walker, but their bound is the grunt divisor
        // `dmg / (lifeMax * 50)` (`NPC.cs:84474`/`:84506`), so they cannot
        // ride `hit_count` (which multiplies) and get their own arm. Both
        // rows sit under `if (this.life > 0)` (`NPC.cs:84472`/`:84504`) —
        // the LIVE gate this fn already returns on above; the `life == 0`
        // gore sub-arm (605/606, 898/899) is the death lane's.
        388 | 399 => {
            let bound = s.dmg / (s.life_max * 50) as f64;
            let mut count = 0u32;
            while (count as f64) < bound {
                let idx = live_dust(s, 226, -dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.position.x += (s.cx - d.position.x) * 0.25; // `:84477`/`:84509`
                d.position.y += (s.cy - d.position.y) * 0.25;
                d.scale = 0.5; // `:84478`/`:84510`
                count += 1;
            }
        }
        // `:82785-82974`/`:83039-83222` — the solar/Vortex gated-child
        // arms: the dust-241 parent, then a Next(N)==0 gate per iteration
        // spawning the child (solar 6, Vortex 229) with noGravity, scale
        // 1.5, fadeIn 1, velocity ×3. Gates: Next(4) default; Next(2) for
        // 418 (`:82966`) and 427 (`:83093`); 426 rides ×50 (`:83043`).
        518 | 416 | 419 | 415 | 417 | 418 | 426 | 427 | 429 | 425 => {
            let (gate, child, mult) = match s.npc_type {
                418 => (2, 6, 20.0),
                426 => (4, 229, 50.0),
                427 => (2, 229, 20.0),
                429 | 425 => (4, 229, 20.0),
                _ => (4, 6, 20.0),
            };
            for _ in 0..hit_count(s.dmg, s.life_max, mult) {
                live_dust(s, 241, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                if rng.next_max(gate) == 0 {
                    let idx = live_dust(s, child, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.5;
                    d.fade_in = 1.0;
                    d.velocity *= 3.0;
                }
            }
        }
        // `:83247-83254` — the Vortex Larva: ×20 dust 241, NO live child
        // gate (the 229/240 selector lives in the death half only).
        428 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 241, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:83274-83393` — the Nebula gated-child arms: dust 249 parent +
        // the dust-242 child (the same four post-writes). 423 rides ×50
        // (`:83316`); 421/420 gate Next(2) (`:83352`/`:83385`).
        424 | 423 | 421 | 420 => {
            let (gate, mult) = match s.npc_type {
                423 => (4, 50.0),
                421 | 420 => (2, 20.0),
                _ => (4, 20.0),
            };
            for _ in 0..hit_count(s.dmg, s.life_max, mult) {
                live_dust(s, 249, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                if rng.next_max(gate) == 0 {
                    let idx = live_dust(s, 242, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.5;
                    d.fade_in = 1.0;
                    d.velocity *= 3.0;
                }
            }
        }
        // `:84491-84514` — the Stardust Cells' live ring: the bound is
        // `10.0 + dmg / 10.0` (NO lifeMax term). Per iteration: the DEAD
        // vector10 draws FIRST (NextDouble + Next(24,41), computed never
        // used — the d50 235 precedent), then the dust-229 spawn in the
        // width/4 centre box, the normalized-offset re-anchor, the
        // velocity arm and the scale draw.
        405 | 406 => {
            let bound = 10.0 + s.dmg / 10.0;
            let mut i = 0u32;
            while (i as f64) < bound {
                let num161 = s.w / 4; // `:84497` — INTEGER division
                // `:84498` — the dead vector10: NextDouble then
                // Next(24,41), both consumed, the result never read.
                let _ = rng.next_double();
                let _ = rng.next_range(24, 41);
                let idx = dust.new_dust(
                    rng, ctx, world,
                    Vec2::new(s.cx - num161 as f32, s.cy - num161 as f32),
                    num161 * 2, num161 * 2, 229, 0.0, 0.0, 0, Color::default(), 1.0,
                ); // `:84499`
                let d = dust.slot_mut(idx);
                // `:84501-84502` — `Vector2.Normalize(pos - Centre)` is
                // XNA's `v * (1f / (float)Math.Sqrt(x*x + y*y))`: the f32
                // sum squares feed a DOUBLE sqrt, the reciprocal is
                // multiplied (not divided), and there is NO zero guard —
                // a zero offset gives `0 * +Inf` = NaN, not zero.
                let off = Vec2::new(d.position.x - s.cx, d.position.y - s.cy);
                let sq = off.x * off.x + off.y * off.y;
                let inv = 1.0f32 / ((sq as f64).sqrt() as f32);
                let n = off * inv;
                d.position = Vec2::new(
                    s.cx + n.x * num161 as f32 * s.scale - 4.0,
                    s.cy + n.y * num161 as f32 * s.scale - 4.0,
                );
                if i < 30 {
                    // `:84505` — the spawn velocity's length, ×2.
                    let vlen = d.velocity.length();
                    d.velocity = n * vlen * 2.0;
                } else {
                    // `:84509` — `2f * vector11 * Next(45,91) / 10f`:
                    // the C# multiplies the vector FIRST, then divides.
                    d.velocity = (n * 2.0) * rng.next_range(45, 91) as f32 / 10.0;
                }
                d.no_gravity = true; // `:84511`
                d.scale = 0.7 + rng.next_float(); // `:84512`
                i += 1;
            }
        }
        // `:83481-83645` — the Stardust dust-17 arms: parent then the
        // Next(N)==0 dust-229 child with ONLY noGravity (no scale/fade/
        // velocity writes — unlike the solar/Vortex/Nebula children).
        // 409 ×50 Next(4), 410 ×10 Next(4), 407 ×50 Next(2) scale-0.75
        // Transparent parent, 411 ×20 Next(4).
        409 | 410 | 407 | 411 => {
            let (mult, gate) = match s.npc_type {
                409 => (50.0, 4),
                410 => (10.0, 4),
                407 => (50.0, 2),
                _ => (20.0, 4),
            };
            let parent_scale = if s.npc_type == 407 { 0.75 } else { 1.0 };
            for _ in 0..hit_count(s.dmg, s.life_max, mult) {
                live_dust(
                    s, 17, dir, -1.0, 0, Color::TRANSPARENT, parent_scale,
                    rng, dust, ctx, world,
                );
                if rng.next_max(gate) == 0 {
                    let idx = live_dust(s, 229, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                    dust.slot_mut(idx).no_gravity = true;
                }
            }
        }
        // `:84651-84686` — the Stardust Worm Head's LIVE arm (g60 owns
        // the DEATH half `:84687-84723`, a different site): ×(dmg/
        // lifeMax·3), per iteration the Next(3)==0 head dust 17 (dir,
        // -1, Transparent, scale 0.75) + the Next(2)==0 head dust-229
        // noGravity child, THEN the oldPos trail loop — EVERY slot of
        // the RESIZED 36 (`NPCID.cs:4809` 402→36) draws Next(4) FIRST
        // (`:84668`); on == 0 a zero slot BREAKS (`:84670-84673`,
        // inside the gate — later slots draw nothing), else the SAME
        // 17/229 gated pair spawns AT the slot (`:84674-84682`, raw
        // float position, no (int) cast here).
        402 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 3.0) {
                if rng.next_max(3) == 0 {
                    live_dust(
                        s, 17, dir, -1.0, 0, Color::TRANSPARENT, 0.75,
                        rng, dust, ctx, world,
                    ); // `:84659`
                }
                if rng.next_max(2) == 0 {
                    let idx = live_dust(s, 229, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                    dust.slot_mut(idx).no_gravity = true; // `:84663-84664`
                }
                for &slot in &s.old_pos[..s.trail_len] {
                    if rng.next_max(4) == 0 {
                        if slot == Vec2::ZERO {
                            break; // `:84670-84673` — an unfilled slot
                        }
                        if rng.next_max(3) == 0 {
                            dust.new_dust(
                                rng, ctx, world, slot, s.w, s.h, 17,
                                dir, -1.0, 0, Color::TRANSPARENT, 0.75,
                            ); // `:84676`
                        }
                        if rng.next_max(2) == 0 {
                            let idx = dust.new_dust(
                                rng, ctx, world, slot, s.w, s.h, 229,
                                0.0, 0.0, 0, Color::default(), 1.0,
                            ); // `:84680`
                            dust.slot_mut(idx).no_gravity = true;
                        }
                    }
                }
            }
        }
        // `:83740-83773` — the sandwalker group: ×20 dust 5 + the
        // Next(4)==0 && child>0 gate. The gate draw rides for EVERY type
        // (the `&&` short-circuits on the DRAW result, not before it);
        // 524's child id is 0 → the draw happens, no spawn.
        524..=527 => {
            let child = match s.npc_type {
                525 => 75,
                526 => 170,
                527 => 67,
                _ => 0, // `:83742` — 524 has no child
            };
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                if rng.next_max(4) == 0 && child > 0 {
                    let idx = live_dust(s, child, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                    let d = dust.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.5;
                    d.fade_in = 1.0;
                    d.velocity *= 3.0;
                }
            }
        }
        // `:83797-83810` — 528/529: ×20 dust 5, no gate.
        528 | 529 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:83824-83831` — the sand sharks 530/531: ×30 dust 250, alpha
        // 100 (the ChildSafety re-type lives inside new_dust).
        530 | 531 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 30.0) {
                live_dust(s, 250, dir, -1.0, 100, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:83846-83853` — the Desert Spirit: ×50 dust 5, alpha 100.
        532 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 5, dir, -1.0, 100, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:83867-83876` — the Desert Djinn: ×50 dust 27 at (0,0), alpha
        // 50 scale 1.5, velocity ×2 + noGravity (the death half's fadeIn
        // 1 is g60's — the LIVE arm writes none).
        533 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 27, 0.0, 0.0, 50, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0; // `:83874`
                d.no_gravity = true; // `:83875`
            }
        }
        // `:83889-83896` — 460: ×100 dust 5.
        460 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:83911-83940` — the tomb crawlers 477/479: ×100 dust 237.
        477 | 479 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 237, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:86642-86718` — the ×100 dust-5 critter/zombie arms (252,
        // 489/586, 534, 490): the death halves' gore batches are g60/d55's.
        252 | 489 | 586 | 534 | 490 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:86730-86815` — the ×150 dust-5 groups: the shark family
        // (65/542-545/692) and the blood-zombie pairs (195/196, 198/199).
        65 | 542..=545 | 692 | 195 | 196 | 198 | 199 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 150.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:86828-86836` — 206: ×150 dust 137.
        206 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 150.0) {
                live_dust(s, 137, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:86848-86856` — 342: ×100 dust 0 (the plain smoke).
        342 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 0, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:86868-86876` — the Zombie Elf trio: ×100 dust 5.
        338..=340 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // The town-NPC live arms (`:87658`/`:88288`/`:88311`/`:88331`/
        // `:88354`/`:88374`/`:88397`/`:88082`/`:88105`/`:87928`): ×100
        // dust 5 — the death halves' 2.5× shimmer gore rows are g60/d55's.
        // NOTE 663 (Princess) is captured by the town-pet arm at `:88046`
        // (whose body is `life <= 0` only), so a LIVE 663 hit emits nothing;
        // the `:88411-88419` dust-5 arm is unreachable (an earlier else-if
        // matches 663 first), so it must not be ported.
        17 | 18 | 19 | 38 | 20 | 207 | 208 | 227 | 228 | 22 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:88661-88692` — Santa + the pirate group: ×50 dust 26.
        453 | 269..=276 | 281..=286 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 26, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:88724-88733` — the DD2 skeletons: ×100 dust 174, post-spawn
        // scale 1.1 + noGravity (the death half's 1.5·dir/-0.5 ×2/1.4 is
        // g60's).
        277..=280 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(s, 174, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.scale = 1.1; // `:88731`
                d.no_gravity = true; // `:88732`
            }
        }
        // `:88744-88753` — 341: ×50 dust 196 at (0,0).
        341 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 196, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:89921-89953` — the Mimics: ×50, the ai[3] chest-type selector
        // (`:89924-89931`), (0,0).
        85 | 629 => {
            let mut t = 7;
            if s.ai3 == 2.0 {
                t = 10;
            }
            if s.ai3 == 3.0 {
                t = 37;
            }
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, t, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:88796-88805` — the 473-476 group: ×50 dust 31 at (0,0).
        473..=476 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 31, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:89979-90041` — the Ice Elemental / Pigron trio: ×50 at (0,0), scale 1.5,
        // velocity ×1.5 + noGravity (169 → 92, 170/180 → 54, 171 → 16).
        169 | 170 | 180 | 171 => {
            let t = match s.npc_type {
                169 => 92,
                170 | 180 => 54,
                _ => 16,
            };
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, t, 0.0, 0.0, 0, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.5;
                d.no_gravity = true;
            }
        }
        // `:88934-88943` — the mummies: ×50 dust 31, (0,0), scale 1.5,
        // velocity ×2 + noGravity.
        78 | 79 | 80 | 630 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 31, 0.0, 0.0, 0, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:88959-88968`/`:89026-89035` — the wraith group + 315: ×50
        // dust 54, (0,0), alpha 50, scale 1.5, velocity ×2 + noGravity.
        82 | 158 | 159 | 250 | 253 | 315 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 54, 0.0, 0.0, 50, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:88984-88992` — 316/330: ×100 dust 192, alpha 100, the grey
        // tint, noGravity.
        316 | 330 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(
                    s, 192, dir, -1.0, 100, Color::new(100, 100, 100, 100), 1.0,
                    rng, dust, ctx, world,
                );
                dust.slot_mut(idx).no_gravity = true; // `:88991`
            }
        }
        // `:89003-89013` — 662: ×100 dust 180 at the NPC's own velocity,
        // velocity ×2 + noGravity + scale 1.4.
        662 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(s, 180, s.vx, s.vy, 0, Color::default(), 1.0, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
                d.scale = 1.4;
            }
        }
        // `:89053-89062` — the FungiSpore group: ×50 dust 165, (0,0),
        // alpha 50, scale 1.5, velocity ×2 + noGravity.
        254..=261 | 634 | 635 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 165, 0.0, 0.0, 50, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 2.0;
                d.no_gravity = true;
            }
        }
        // `:89099-89107` — the Bone Serpent segments: ×50 dust 26.
        39 | 40 | 41 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 26, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:89115-89128` — the Cursed Skull: ×30 PAIRS at the reflected
        // velocity — dust 15 (alpha 100, scale 1.8, noLight+noGravity,
        // ×1.3) then dust 26 (scale 0.9, noLight, ×1.3).
        34 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 30.0) {
                let idx = live_dust(
                    s, 15, -s.vx * 0.2, -s.vy * 0.2, 100, Color::default(), 1.8,
                    rng, dust, ctx, world,
                );
                let d = dust.slot_mut(idx);
                d.no_light = true; // `:89122`
                d.no_gravity = true; // `:89123`
                d.velocity *= 1.3; // `:89124`
                let idx = live_dust(
                    s, 26, -s.vx * 0.2, -s.vy * 0.2, 0, Color::default(), 0.9,
                    rng, dust, ctx, world,
                ); // `:89125`
                let d = dust.slot_mut(idx);
                d.no_light = true; // `:89126`
                d.velocity *= 1.3; // `:89127`
            }
        }
        // `:89144-89154` — 289: ×30 dust 181, the 15-shape single.
        289 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 30.0) {
                let idx = live_dust(
                    s, 181, -s.vx * 0.2, -s.vy * 0.2, 100, Color::default(), 1.8,
                    rng, dust, ctx, world,
                );
                let d = dust.slot_mut(idx);
                d.no_light = true;
                d.no_gravity = true;
                d.velocity *= 1.3;
            }
        }
        // `:84670-84694` — the lunar pillars: ×100 dust 4, alpha 150,
        // the per-type tint (`:84672-84688`).
        333..=336 => {
            let tint = match s.npc_type {
                333 => Color::new(73, 147, 221, 200),
                334 => Color::new(24, 146, 79, 200),
                335 => Color::new(194, 46, 50, 200),
                _ => Color::new(228, 200, 1, 200),
            };
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 4, dir, -1.0, 150, tint, 1.0, rng, dust, ctx, world);
            }
        }
        // `:84704-84711` — 537: ×100 dust 32.
        537 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 32, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:84776-84784` — 352: ×100 dust 67, noGravity.
        352 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(s, 67, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                dust.slot_mut(idx).no_gravity = true; // `:84783`
            }
        }
        // `:84795-84916` — the Pumpkin/Frost Moon boss parts: ×100,
        // alpha 0 default colour; 305-314 → 194 scale 1.1, 327 → 189
        // scale 1.1, 325/326 → 191 scale 1.1, 344 → 196 scale 1, 304 →
        // 189 scale 1.3.
        305..=314 | 327 | 325 | 344 | 326 | 304 => {
            let (t, sc) = match s.npc_type {
                305..=314 => (194, 1.1),
                327 => (189, 1.1),
                325 | 326 => (191, 1.1),
                344 => (196, 1.0),
                _ => (189, 1.3), // 304
            };
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, t, dir, -1.0, 0, Color::default(), sc, rng, dust, ctx, world);
            }
        }
        // `:85497-85505` — 122: ×50 dust 72, alpha 200, vel ×1.5.
        122 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 72, 0.0, 0.0, 200, Color::default(), 1.0, rng, dust, ctx, world);
                dust.slot_mut(idx).velocity *= 1.5; // `:85504`
            }
        }
        // `:85516-85523` — the Pixie: ×50 dust 55, alpha 200, this.color.
        75 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 55, 0.0, 0.0, 200, s.color, 1.0, rng, dust, ctx, world);
            }
        }
        // `:84926-84933` — 302: ×100 dust 192, alpha 100, the grey tint.
        302 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(
                    s, 192, dir, -1.0, 100, Color::new(100, 100, 100, 100), 1.0,
                    rng, dust, ctx, world,
                );
            }
        }
        // `:84944-84951` — the Golem parts: ×100 dust 148.
        245..=249 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 148, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:85010-85017` — 204: ×100 dust 4, alpha 100, the green tint.
        204 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(
                    s, 4, dir, -1.0, 100, Color::new(149, 208, 104, 255), 1.0,
                    rng, dust, ctx, world,
                );
            }
        }
        // `:89654-89681`/`:89811-89822`/`:87238-87245` — the ×100 dust-5
        // tail rows: 480, 185, the chain's final else 156, the Brain 266.
        480 | 185 | 156 | 266 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:87259-87266` — the Creeper: ×50 dust 5.
        267 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:82476-82537` — the DD2 beast Direct bursts: dust 5 at
        // (dir,-1), velocity ×2.5; 620 scale 1.7, 619 fadeIn 1.7, 618
        // scale 2 (the death half's 2.5 is g60's).
        620 | 619 | 618 => {
            let mult = if s.npc_type == 618 { 200.0 } else { 150.0 };
            for _ in 0..hit_count(s.dmg, s.life_max, mult) {
                let idx = dust.new_dust_direct(
                    rng, ctx, world, Vec2::new(s.x, s.y), s.w, s.h, 5,
                    dir, -1.0, 0, Color::default(), 1.0,
                );
                let d = dust.slot_mut(idx);
                d.velocity *= 2.5;
                match s.npc_type {
                    620 => d.scale = 1.7,   // `:82484`
                    619 => d.fade_in = 1.7, // `:82510`
                    _ => d.scale = 2.0,     // `:82536`
                }
            }
        }
        // `:82862-82869` — the Solar Crawltipedes: ×50 dust 241, no
        // live child gate (the 6-dust pairs are death-half only).
        412..=414 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 241, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:83953-83961` — 478: FLAT 10 dust 238, noGravity.
        478 => {
            for _ in 0..10 {
                let idx = live_dust(s, 238, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                dust.slot_mut(idx).no_gravity = true; // `:83960`
            }
        }
        // `:83975-84070` — the blood-critter ×100 dust-5 rows:
        // 466/468/469/463/461.
        466 | 468 | 469 | 463 | 461 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:84085-84092` — 462: ×100 dust 5.
        462 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:84281-84288` — 381: the martian divisor, dust 227.
        381 => {
            let bound = s.dmg / (s.life_max * 50) as f64;
            let mut count = 0u32;
            while (count as f64) < bound {
                live_dust(s, 227, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                count += 1;
            }
        }
        // `:87606-87613` — the EoW segments 95/96/97: ×50 dust 5.
        95 | 96 | 97 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:89167-89174` — the Skeletron hands (35/36/68): ×100 dust 26.
        35 | 36 | 68 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 26, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:88641-88650` — the Deerclops: NO live dust; the clamped
        // count max(1, min(5, (int)(dmg/lifeMax·3))) × gore 1008
        // (batch 35 — the f5 hand-off). Each gore's position = Centre +
        // ((-w + (int)(w·NextFloat))·0.5, (-h + (int)(h·NextFloat))·0.5)
        // — TWO NextFloat argument draws (X then Y, int truncation
        // BEFORE the ×0.5) BEFORE the spawn, this.scale carried (f5's
        // death twin `:88654` shape, the :88648 site).
        694 => {
            let raw = (s.dmg / s.life_max as f64 * 3.0) as i32;
            let count = raw.clamp(1, 5);
            for _ in 0..count {
                let ox = (-s.w + (s.w as f32 * rng.next_float()) as i32) as f32 * 0.5;
                let oy = (-s.h + (s.h as f32 * rng.next_float()) as i32) as f32 * 0.5;
                gore.new_gore(
                    rng, world, Vec2::new(s.cx + ox, s.cy + oy),
                    Vec2::new(s.vx, s.vy), 1008, s.scale,
                ); // `:88648`
            }
        }
        // `:85027-85034` — 225: ×100 dust 4, alpha 100, the blue tint.
        225 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(
                    s, 4, dir, -1.0, 100, Color::new(0, 80, 255, 100), 1.0,
                    rng, dust, ctx, world,
                );
            }
        }
        // `:85045-85052` — 243: ×150 dust 161.
        243 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 150.0) {
                live_dust(s, 161, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `:85378-85385` — the Toxic Sludge: ×100 dust 4, this.alpha,
        // the (210,230,140) tint.
        141 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(
                    s, 4, dir, -1.0, s.alpha, Color::new(210, 230, 140, 255), 1.0,
                    rng, dust, ctx, world,
                );
            }
        }
        // `:85358-85366` — the Frost Legion trio: ×100 dust 76,
        // noGravity (the death half's ×1.2 scale is g60's).
        143 | 144 | 145 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(s, 76, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                dust.slot_mut(idx).no_gravity = true; // `:85365`
            }
        }
        // `:87165-87183` — the Plantera parts: ×100. The 262 arm gates
        // Next(3)!=0 → 166 ONLY above half life (`this.life >
        // this.lifeMax / 2`, INTEGER half); below half — and for
        // 263/264 — the else spawns 167 with NO draw (the `:87175`
        // type-265 condition is dead inside this group).
        262 | 263 | 264 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                if s.npc_type == 262 && s.life > s.life_max / 2 && rng.next_max(3) != 0 {
                    live_dust(s, 166, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                } else {
                    live_dust(s, 167, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                }
            }
        }
        // `NPC.cs:86432-86443` — 154: ×50 dust 67 at the NPC's own velocity,
        // alpha 90 scale 1.5, noGravity + velocity ×0.2.
        154 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 67, s.vx, s.vy, 90, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.no_gravity = true; // `:86439`
                d.velocity *= 0.2; // `:86441`
            }
        }
        // `NPC.cs:91002-91035` — the Man Eaters (43/56) + 175: ×100 dust 40,
        // this.alpha/color, scale 1.2.
        43 | 56 | 175 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 40, dir, -1.0, s.alpha, s.color, 1.2, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:91036-91070`/`:89131-89191`/`:88821-88862` — the ×100 dust-5
        // group: 48, the demons 62/66, the Zoologist, the Travelling
        // Merchant, the Tax Collector, 86.
        48 | 62 | 66 | 633 | 368 | 441 | 86 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:88276-88293` — the corruption trio 83/84/179: ×50 dust 31,
        // (0,0), scale 1.5, noGravity — the LIVE arm has NO velocity ×2
        // (the `:88291` write is death-half only).
        83 | 84 | 179 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 31, 0.0, 0.0, 0, Color::default(), 1.5, rng, dust, ctx, world);
                dust.slot_mut(idx).no_gravity = true; // `:88283`
            }
        }
        // `NPC.cs:88598-88626`/`:88683-88701`/`:88719-88735` — the corruption
        // floaters (217-219), the Clinger and the Seeker segments: ×100
        // dust 18 with the NPC's alpha/color/scale.
        217 | 218 | 219 | 101 | 98 | 99 | 100 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, s.alpha, s.color, s.scale, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:88863-88898` — 155/329: ×100 dust 5.
        155 | 329 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:88899-88938` — 163/238/164/165: ×100 dust 18, PLAIN (no NPC
        // alpha/color/scale rows — unlike the :88598 group).
        163 | 238 | 164 | 165 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:90865-90884` — the Goblin Summoner: ×100 dust 5.
        471 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:90885-90911` — 472: ×100 dust 5, the per-dust Next(3)!=0 →
        // noGravity AFTER the spawn internals, then alpha 100 ALWAYS.
        472 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                if rng.next_max(3) != 0 {
                    d.no_gravity = true; // `:90894`
                }
                d.alpha = 100; // `:90896`
            }
        }
        // `NPC.cs:88939-89130`/`:89266-89323` — the ×100 dust-5 group: the
        // corruption misc (239/240, 241, 242), the bound trio + Wizard
        // (105-108), the bound Mechanic (123/124), 550, the Golfers
        // (588/589), 229, 142.
        239 | 240 | 241 | 242 | 105..=108 | 123 | 124 | 550 | 588 | 589 | 229 | 142 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:88959-88978` — 236/237: ×100 dust 18, plain.
        236 | 237 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 18, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:89324-89409`/`:89576-89650`/`:87742-87776` — the ×100 dust-5
        // group: 178, the Stylists, 37, the Clothier, 209, the pirates
        // 212-216, the Vulture, 301.
        178 | 353 | 354 | 37 | 54 | 209 | 212..=216 | 61 | 301 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:89410-89429` — 160: ×100 dust 26 (the skeleton dust, not 5).
        160 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 26, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:89651-89674` — 220/221: ×50 dust 151, scale 0.7.
        220 | 221 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 151, dir, -1.0, 0, Color::default(), 0.7, rng, dust, ctx, world);
            }
        }
        // The DD2 roster's ×20 dust-5 live arms (`NPC.cs:83103-83489`):
        // the goblins/kobolds/drakin/wither beasts.
        // The 551 CheckProgress gate (`:83196-83244`) draws nothing.
        552..=554 | 561..=563 | 555..=557 | 551 | 572 | 573 | 574 | 575 | 570 | 571
        | 568 | 569 | 558..=560 | 564 | 565 | 578 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:83373-83414` — 566/567: ×20 dust 236.
        566 | 567 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 236, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:83415-83451` — 576/577: ×20 dust 273 (the ChildSafety
        // re-type lives inside new_dust).
        576 | 577 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 273, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:83594-83695` — the 541/546 PAIRS: dust 268 twice per
        // iteration, the XNA `new Color(r,g,b) * 0.7f` byte truncation
        // ((222,108,48,255)·0.7 → 155,75,33,178; (150,108,78,255)·0.7 →
        // 105,75,54,178), noGravity, scale 1.5, fadeIn 0.7, velocity ×3.
        // The 268 spawn is the 4-arg NewDust (speeds 0, alpha 0, scale 1).
        541 | 546 => {
            let (mult, tint) = if s.npc_type == 541 {
                (200.0, Color::new(155, 75, 33, 178))
            } else {
                (50.0, Color::new(105, 75, 54, 178))
            };
            for _ in 0..hit_count(s.dmg, s.life_max, mult) {
                for _ in 0..2 {
                    let idx = live_dust(s, 268, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                    let d = dust.slot_mut(idx);
                    d.color = tint;
                    d.no_gravity = true;
                    d.scale = 1.5;
                    d.fade_in = 0.7;
                    d.velocity *= 3.0;
                }
            }
        }
        // `NPC.cs:82899-82926` — 668: ×100 dust 5, scale 1.2.
        668 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.2, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:82927-82967` — the Empress: ×100, the Next(2) selector BEFORE
        // the spawn (0 → dust 67, else 69).
        636 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let t = if rng.next_max(2) == 0 { 67 } else { 69 };
                live_dust(s, t, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:83696-83712` — 378: ×50 dust 7 at (0,0) (the 4-arg NewDust).
        378 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                live_dust(s, 7, 0.0, 0.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:85209-85228` — 379/438: the martian divisor bound, dust 5.
        379 | 438 => {
            let bound = s.dmg / (s.life_max * 50) as f64;
            let mut count = 0u32;
            while (count as f64) < bound {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                count += 1;
            }
        }
        // `NPC.cs:85229-85266` — the Cultist: ×100 dust 5, (0,0), scale 1.5,
        // velocity ×1.5 + noGravity.
        439 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                let idx = live_dust(s, 5, 0.0, 0.0, 0, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.5;
                d.no_gravity = true;
            }
        }
        // `NPC.cs:85287-85316` — 454-459: ×50 dust 16, the same shape.
        454..=459 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                let idx = live_dust(s, 16, 0.0, 0.0, 0, Color::default(), 1.5, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.velocity *= 1.5;
                d.no_gravity = true;
            }
        }
        // `NPC.cs:83737-83759` — the fairies: ×50 dust 278 NewDustDirect in the
        // (4+4) centre box, alpha 200, the Lerp(arg NextFloat) tint,
        // scale 0.65, noGravity. The colour pairs are the MonoGame named
        // colours (`:83739-83750`).
        583 | 584 | 585 => {
            let (value, value2) = match s.npc_type {
                584 => (Color::new(50, 205, 50, 255), Color::new(32, 178, 170, 255)),
                585 => (Color::new(65, 105, 225, 255), Color::new(173, 216, 230, 255)),
                _ => (Color::new(255, 105, 180, 255), Color::new(255, 182, 193, 255)),
            };
            for _ in 0..hit_count(s.dmg, s.life_max, 50.0) {
                // The Lerp amount draws BEFORE the spawn (argument order).
                let t = rng.next_float();
                let ch = |x: u8, y: u8| {
                    (x as f32 + (y as f32 - x as f32) * t) as u8
                };
                let tint = Color::new(
                    ch(value.r, value2.r), ch(value.g, value2.g),
                    ch(value.b, value2.b), ch(value.a, value2.a),
                );
                let idx = dust.new_dust_direct(
                    rng, ctx, world,
                    Vec2::new(s.cx - 2.0, s.cy - 2.0), 8, 8, 278,
                    0.0, 0.0, 200, tint, 0.65,
                );
                dust.slot_mut(idx).no_gravity = true; // `:83757`
            }
        }
        // `NPC.cs:83771-83827` — the blood-critter groups: ×100 with the NPC
        // rows (513-515/510-512 → dust 250, 621-623 → dust 5).
        513..=515 | 510..=512 | 621..=623 => {
            let t = if s.npc_type >= 621 { 5 } else { 250 };
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, t, dir, -1.0, s.alpha, s.color, s.scale, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:86838-86929`/`:86975-86992` — the ×30 dust-5 critter
        // groups: 153, 177, 494/495, 496/497, 498-506, 611/689.
        153 | 177 | 494 | 495 | 496 | 497 | 498..=506 | 611 | 689 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 30.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:86993-87011` — 624: ×20 dust 5.
        624 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87012-87030` — 628: ×20 dust 3.
        628 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 3, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87031-87074` — the butterfly/moth groups: ×20, the per-type
        // dust 86+offset below the group's last id, else 138.
        646..=652 | 639..=645 => {
            let t = match s.npc_type {
                646..=651 => 86 + (s.npc_type - 646), // `:87033-87037`
                639..=644 => 86 + (s.npc_type - 639), // `:87056-87060`
                _ => 138, // 652 / 645
            };
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, t, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87075-87351` — the ×20 dust-5 critter/dust groups: the big
        // list, the penguins/168/470, 361, the ducks.
        46 | 55 | 67 | 74 | 102 | 224 | 230 | 297 | 298 | 299 | 300 | 303 | 337 | 538
        | 540 | 587 | 610 | 614 | 616 | 617 | 625 | 626 | 627 | 615 | 671..=675
        | 148 | 149 | 168 | 470 | 361 | 362..=365 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87278-87307` — the bound town slimes: 687 → dust 16, 685 →
        // dust 0 (the death PoofOfSmoke is g60's).
        687 | 685 => {
            let t = if s.npc_type == 687 { 16 } else { 0 };
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, t, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87308-87351` — the fish pair 607/688: ×20 dust 45.
        607 | 688 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 45, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87352-87378` — the scorpions: ×20 dust 203.
        366 | 367 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 203, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87406-87543` — the ×20 dust-5 groups: the seagulls, grebes,
        // Nutcrackers, Krampus, Elf Archer, the corruption critters
        // (47/57/58/464/465).
        602 | 603 | 608 | 609 | 348 | 349 | 351 | 350 | 47 | 57 | 58 | 464 | 465 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87544-87583` — the spectral group: ×100 dust 5, this.alpha.
        173 | 174 | 181 | 182 | 268 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, s.alpha, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87639-87655` — 157: ×100 dust 5.
        157 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:87680-87741` — the antlions: dust 250; the Larvae (582)
        // overrides the live multiplier to 30 (`:87684-87688`).
        69 | 581 | 580 | 508 | 509 | 582 => {
            let mult = if s.npc_type == 582 { 30.0 } else { 100.0 };
            for _ in 0..hit_count(s.dmg, s.life_max, mult) {
                live_dust(s, 250, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:85645-85664`/`:85703-85747` — the martian-divisor rows:
        // Scutlix 227, 482/483 dust 240, 631 dust 1.
        391 | 482 | 483 | 631 => {
            let t = match s.npc_type {
                391 => 227,
                482 | 483 => 240,
                _ => 1,
            };
            let bound = s.dmg / (s.life_max * 50) as f64;
            let mut count = 0u32;
            while (count as f64) < bound {
                live_dust(s, t, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                count += 1;
            }
        }
        // `NPC.cs:85665-85702` — the saucer parts: ×20 dust 228 at (-dir,-1),
        // the Centre-Lerp 0.25 + scale 0.5 (the 384 shape).
        392..=395 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 20.0) {
                let idx = live_dust(s, 228, -dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
                let d = dust.slot_mut(idx);
                d.position.x += (s.cx - d.position.x) * 0.25;
                d.position.y += (s.cy - d.position.y) * 0.25;
                d.scale = 0.5;
            }
        }
        // `NPC.cs:88033-88071` — 343/691: ×100 dust 5.
        343 | 691 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 100.0) {
                live_dust(s, 5, dir, -1.0, 0, Color::default(), 1.0, rng, dust, ctx, world);
            }
        }
        // `NPC.cs:82821-82875` — the Prismatic Lacewing / Empress Butterfly
        // (661)'s live shimmer: ×100 loop,
        // the Next(5)==0 gate per iteration; the hsl colour arg (×0.5
        // byte truncation, alpha 255·0.5 → 127), dust 267; the position
        // re-anchor = Centre + NextVector2Circular(w,h) (NextFloat unit
        // angle then NextFloat radius), velocity = pos − Centre,
        // noGravity, fadeIn 0.6 + NextFloat·0.7, scale 0.35; the
        // CloneDust sibling when the slot is not the sentinel.
        661 => {
            let bound = s.dmg / s.life_max as f64 * 100.0;
            let mut i = 0u32;
            while (i as f64) < bound {
                if rng.next_max(5) == 0 {
                    // `:82830` — hslToRgb(i/100 % 1, 1, 0.5) * 0.5f.
                    let hsl = tr_core::tile_light::hsl_to_rgb(i as f32 / 100.0 % 1.0, 1.0, 0.5);
                    let tint = Color::new(
                        (hsl[0] * 255.0 * 0.5) as u8,
                        (hsl[1] * 255.0 * 0.5) as u8,
                        (hsl[2] * 255.0 * 0.5) as u8,
                        (255.0 * 0.5) as u8,
                    );
                    let idx = live_dust(s, 267, 0.0, 0.0, 0, tint, 1.0, rng, dust, ctx, world);
                    // `:82832` — NextVector2Circular: unit angle draw,
                    // then the radius draw (Utils.cs:1261-1268).
                    let angle = (std::f32::consts::TAU * rng.next_float()) as f64;
                    let unit = Vec2::new(angle.cos() as f32, angle.sin() as f32);
                    let circ = unit * Vec2::new(s.w as f32, s.h as f32) * rng.next_float();
                    let d = dust.slot_mut(idx);
                    d.position = Vec2::new(s.cx + circ.x, s.cy + circ.y);
                    d.velocity = d.position - Vec2::new(s.cx, s.cy); // `:82833`
                    d.no_gravity = true; // `:82834`
                    d.fade_in = 0.6 + rng.next_float() * 0.7; // `:82835`
                    d.scale = 0.35; // `:82836`
                    if idx != 6000 {
                        // `:82837-82845` — the CloneDust sibling.
                        let sib = dust.clone_dust(rng, ctx, world, idx);
                        let sd = dust.slot_mut(sib);
                        sd.scale /= 2.0;
                        sd.fade_in *= 0.85;
                        sd.color = Color::new(127, 127, 127, 127); // white ×0.5
                    }
                }
                i += 1;
            }
        }
        // `NPC.cs:82876-82898` — 521: ×200 dust-228 NewDustDirect at (6·dir,
        // vy), Transparent, scale 3, noGravity + velocity ×5.
        521 => {
            for _ in 0..hit_count(s.dmg, s.life_max, 200.0) {
                let idx = dust.new_dust_direct(
                    rng, ctx, world, Vec2::new(s.x, s.y), s.w, s.h, 228,
                    6.0 * dir, s.vy, 0, Color::TRANSPARENT, 3.0,
                );
                let d = dust.slot_mut(idx);
                d.no_gravity = true; // `:82883`
                d.velocity *= 5.0; // `:82885`
            }
        }
        // `NPC.cs:90780-90807`/`:90948-90961` — the three spheres are handled
        // ABOVE the life gate (the every-strike arms); this match never
        // sees 25/33/30/665.
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::SlimeVariant;

    fn air() -> World {
        World::new("t".into(), 200, 200)
    }

    /// The whole world on-screen, the full budget — the pool never
    /// culls, every spawn lands (the `update_rng` permissive ctx).
    fn ctx() -> SpawnCtx {
        SpawnCtx {
            game_menu: false,
            game_paused: false,
            generating: false,
            screen_position: Vec2::ZERO,
            screen_size: Vec2::new(200.0 * 16.0, 200.0 * 16.0),
            max_dust_to_draw: 6000,
        }
    }

    fn snap(npc_type: i32, life: i32, life_max: i32, dmg: f64) -> HitDustSnapshot {
        HitDustSnapshot {
            npc_type,
            life,
            life_max,
            dmg,
            hit_dir: 1,
            x: 100.0,
            y: 100.0,
            w: 24,
            h: 18,
            cx: 112.0,
            cy: 109.0,
            vx: 0.0,
            vy: 0.0,
            alpha: 0,
            color: Color::default(),
            scale: 1.0,
            wet: false,
            ai3: 0.0,
            ai1: 0.0,
            old_pos: [Vec2::ZERO; 60],
            // NPCID.Sets.TrailCacheLength (`NPCID.cs:4809`): 402→36,
            // 519/522/620→20, 677→60, everything else the default 10.
            trail_len: match npc_type {
                519 | 522 | 620 => 20,
                402 => 36,
                677 => 60,
                _ => 10,
            },
            // The latch witnesses arm the flag explicitly (the strike
            // entries write localAI[0] — the npc.rs seam's job).
            eye_pop_latched: false,
            santa_half_hp_gore: false,
        }
    }

    /// W4-g62 — the f64 loop bound (`(double)i < dmg / lifeMax * mult`):
    /// the division happens FIRST, so the integer loop index 0 passes
    /// while the bound is > 0 — a 1-damage hit on a 100-HP NPC draws
    /// exactly 1 (0.01 × 100), and a 0.5-damage hit also draws 1
    /// (0.005 × 100 = 0.5 > 0).
    #[test]
    fn w4_g62_the_live_loop_bound_is_f64_division_first() {
        assert_eq!(hit_count(1.0, 100, 100.0), 1);
        assert_eq!(hit_count(0.5, 100, 100.0), 1);
        assert_eq!(hit_count(10.0, 100, 100.0), 10);
        // The bat ×30 and skeleton ×50 multipliers: the bound is a
        // real fraction, so the integer index 0 still passes.
        assert_eq!(hit_count(1.0, 100, 30.0), 1); // 0.3
        assert_eq!(hit_count(4.0, 100, 30.0), 2); // 1.2
        assert_eq!(hit_count(2.0, 100, 50.0), 1); // 1.0
        assert_eq!(hit_count(2.0, 100, 50.0), 1);
        // An overkill on a live snapshot still counts (the C# does not
        // clamp dmg to life).
        assert_eq!(hit_count(200.0, 100, 100.0), 200);
    }

    /// W4-g62 — the death gate: a `life <= 0` snapshot emits nothing
    /// and draws NOTHING (the death halves are g59/g60's lane).
    #[test]
    fn w4_g62_a_dead_snapshot_draws_nothing() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for life in [0, -5] {
            let s = snap(1, life, 25, 10.0);
            let mut rng = UnifiedRandom::new(7);
            let twin = UnifiedRandom::new(7);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            assert_eq!(rng, twin, "no draws for life {life}");
            assert!(dust.slots().iter().all(|d| !d.active));
        }
    }

    /// W4-g62 — the slime arm's draw mirror (`NPC.cs:85858-85864`):
    /// ×(dmg/lifeMax·100) dust 4 with the NPC's alpha/color, each spawn
    /// the verbatim pool internals — replay equals a hand-rolled twin
    /// pool call-for-call, stream included.
    #[test]
    fn w4_g62_the_slime_live_arm_mirrors_the_pool_draws() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut n = Npc::new(NpcKind::Slime, 100.0, 100.0, 1, 0.0);
        n.slime = SlimeVariant::Blue;
        n.hp = 20;
        n.max_hp = 25;
        let s = HitDustSnapshot::capture(&n, 5, 1);
        assert_eq!(s.color, Color::new(0, 80, 255, 100), "the blue row");
        let mut rng = UnifiedRandom::new(11);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        // The twin: 5/25 × 100 = 20 spawns, dust 4, (1, -1), alpha 175,
        // the blue tint, scale 1.
        let mut twin_rng = UnifiedRandom::new(11);
        let mut twin = DustPool::new();
        for _ in 0..20 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 4,
                1.0, -1.0, 175, Color::new(0, 80, 255, 100), 1.0,
            );
        }
        assert_eq!(rng, twin_rng, "the stream matches call-for-call");
        assert_eq!(dust.slots(), twin.slots());
    }

    /// S12 c1185 — the Slimeling's `SetDefaultsFromNetId` case -1
    /// (`NPC.cs:7695-7703` -> `SetDefaults_ForNetId(81, ..., 0.6f)`) writes
    /// no `color`, so the `SetDefaults` head's `color = default`
    /// (0, 0, 0, 0) (`NPC.cs:8566`) stands and `hit_color` yields
    /// `Color::default()` (the old `[255, 255, 255, 255]` row is gone in
    /// `npc/data.rs:166-178`). The live runtime tint (paint / `ai[1]`
    /// morph, `NPC.cs:61272-61385`) is gated `type == 1`, so a Slimeling
    /// (81) never carries a non-default live colour.
    #[test]
    fn w4_g62_the_slimeling_hit_tint_is_the_default_transparent_black() {
        let mut n = Npc::new(NpcKind::Slime, 100.0, 100.0, 1, 0.0);
        n.set_slime_variant(SlimeVariant::Slimeling);
        n.hp = 40;
        n.max_hp = 40;
        let s = HitDustSnapshot::capture(&n, 5, 1);
        assert_eq!(s.color, Color::default(), "case -1 leaves color default");
        // A plain Blue Slime keeps its SetDefaults row.
        let mut blue = Npc::new(NpcKind::Slime, 100.0, 100.0, 1, 0.0);
        blue.slime = SlimeVariant::Blue;
        let sb = HitDustSnapshot::capture(&blue, 5, 1);
        assert_eq!(sb.color, Color::new(0, 80, 255, 100));
    }

    /// W4-g62 — the zombie group's tail draws (`NPC.cs:88072-88102`):
    /// the 186 gore gate consumes exactly ONE Next(5) after the dust
    /// loop; on ==0 the body 242 spawns (batch 35 — the f5 hand-off),
    /// otherwise nothing; a plain zombie draws none.
    #[test]
    fn w4_g62_the_pincushion_gore_gate_draws_once() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(186, 40, 40, 4.0); // ×100 → 10 dusts
        let mut rng = UnifiedRandom::new(3);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(3);
        let mut twin = DustPool::new();
        let mut twin_gore = GorePool::new();
        for _ in 0..10 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        if twin_rng.next_max(5) == 0 {
            // `:88080-88082` — the gated body, scale 1f default, at position.
            twin_gore.new_gore(&mut twin_rng, &world, Vec2::new(100.0, 100.0), Vec2::ZERO, 242, 1.0);
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        assert_eq!(gore.slots(), twin_gore.slots());
        // The plain zombie (3) has no gate draw.
        let p = snap(3, 40, 40, 4.0);
        let mut rng2 = UnifiedRandom::new(3);
        let mut dust2 = DustPool::new();
        replay_hit_dust(&p, &mut rng2, &mut dust2, &mut gore, &ctx, &world);
        let mut plain_rng = UnifiedRandom::new(3);
        let mut plain = DustPool::new();
        for _ in 0..10 {
            plain.new_dust(
                &mut plain_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(rng2, plain_rng);
        assert_eq!(dust2.slots(), plain.slots());
    }

    /// W4-g62 — the SlimedZombie's extra loop (`NPC.cs:88088-88094`):
    /// ×200 dust 4 at height 24 (NOT the NPC's 18), alpha 125, the blue
    /// tint — after the ×100 dust-5 main loop.
    #[test]
    fn w4_g62_the_slimed_zombie_extra_loop_rides_height_24() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(187, 50, 50, 1.0); // main ×2, extra ×4
        let mut rng = UnifiedRandom::new(5);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(5);
        let mut twin = DustPool::new();
        for _ in 0..2 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        for _ in 0..4 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 24, 4,
                1.0, -1.0, 125, Color::new(0, 80, 255, 100), 1.0,
            );
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 — the zombie-goldfish dry triple (`NPC.cs:88095-88101`):
    /// 590/591 spawn 3 dust 6 ONLY when `!base.wet`; the wet snapshot
    /// stops after the main loop.
    #[test]
    fn w4_g62_the_zombie_goldfish_triple_is_wet_gated() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(590, 30, 30, 3.0); // main ×10
        let mut rng = UnifiedRandom::new(9);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let dry_count = dust.slots().iter().filter(|d| d.active).count();
        assert_eq!(dry_count, 13, "10 main + 3 dry dust 6");
        s.wet = true;
        let mut rng2 = UnifiedRandom::new(9);
        let mut dust2 = DustPool::new();
        replay_hit_dust(&s, &mut rng2, &mut dust2, &mut gore, &ctx, &world);
        assert_eq!(dust2.slots().iter().filter(|d| d.active).count(), 10);
        assert_ne!(rng, rng2, "the dry triple's internals drew");
    }

    /// W4-g62 — the EoS/hornet arms pass the NPC's alpha/color/scale
    /// through (`NPC.cs:88648-88656`/`:90962-90970`): dust 18, scale = this.scale.
    #[test]
    fn w4_g62_the_eos_arm_passes_the_npc_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(6, 40, 40, 2.0); // ×5
        s.alpha = 55;
        s.color = Color::new(1, 2, 3, 4);
        s.scale = 1.1;
        let mut rng = UnifiedRandom::new(13);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(13);
        let mut twin = DustPool::new();
        for _ in 0..5 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 18,
                1.0, -1.0, 55, Color::new(1, 2, 3, 4), 1.1,
            );
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // The hornet group shares the shape (dust 18, ×100).
        let h = snap(42, 40, 40, 2.0);
        let mut rng3 = UnifiedRandom::new(13);
        let mut dust3 = DustPool::new();
        replay_hit_dust(&h, &mut rng3, &mut dust3, &mut gore, &ctx, &world);
        let live: Vec<_> = dust3.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 5);
        assert!(live.iter().all(|d| d.dust_type == 18));
    }

    /// W4-g62 — the skeleton arm's dust 26 and ×50 bound
    /// (`NPC.cs:89675-89683`), the bat arm's ×30 (`:86930-86938`).
    #[test]
    fn w4_g62_the_skeleton_and_bat_arms_match_their_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let sk = snap(21, 40, 40, 4.0); // ×50 → 5
        let mut rng = UnifiedRandom::new(17);
        let mut dust = DustPool::new();
        replay_hit_dust(&sk, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 5);
        assert!(live.iter().all(|d| d.dust_type == 26));
        let bat = snap(49, 45, 45, 3.0); // ×30 → 2
        let mut rng2 = UnifiedRandom::new(17);
        let mut dust2 = DustPool::new();
        replay_hit_dust(&bat, &mut rng2, &mut dust2, &mut gore, &ctx, &world);
        assert_eq!(dust2.slots().iter().filter(|d| d.active).count(), 2);
    }

    /// W4-g62 — the capture reads the POST-strike state: the snapshot's
    /// life is the hp the strike left, the velocity the knockback wrote
    /// (the FireImp/sphere arms read it), the box the C# int truncation.
    #[test]
    fn w4_g62_the_capture_reads_the_post_strike_state() {
        let mut n = Npc::new(NpcKind::MotherSlime, 100.0, 100.0, 1, 0.0);
        n.hp = 70;
        n.max_hp = 90;
        n.vx = 2.5;
        n.vy = -3.0;
        let s = HitDustSnapshot::capture(&n, 20, -1);
        assert_eq!(s.npc_type, 16);
        assert_eq!(s.life, 70);
        assert_eq!(s.dmg, 20.0);
        assert_eq!(s.hit_dir, -1);
        assert_eq!((s.vx, s.vy), (2.5, -3.0));
        assert_eq!(s.color, Color::new(0, 0, 0, 50), "the :8975 row");
        // I4-4 — 36x24 x the 1.25 SetDefaults scale = 45x30.
        assert_eq!((s.w, s.h), (45, 30), "the MotherSlime box");
    }

    /// W4-g62 batch 2 — the jellyfish trio's per-type tint
    /// (`NPC.cs:86666-86693`): ×50 dust 4, the blue/pink/green rows.
    #[test]
    fn w4_g62_the_jellyfish_tints_match_the_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, tint) in [
            (63, Color::new(50, 120, 255, 100)),
            (64, Color::new(225, 70, 140, 100)),
            (103, Color::new(70, 225, 140, 100)),
        ] {
            let s = snap(t, 60, 60, 3.0); // ×50 → 3 (3/60·50 = 2.5, i = 0,1,2 < 2.5)
            let mut rng = UnifiedRandom::new(21);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(21);
            let mut twin = DustPool::new();
            for _ in 0..hit_count(3.0, 60, 50.0) {
                twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 4,
                    1.0, -1.0, 0, tint, 1.0,
                );
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
    }

    /// W4-g62 batch 2 — the lava arm's per-dust Next(8) (`NPC.cs:86694-
    /// 86715`): the roll rides AFTER the spawn internals, != 0 sets
    /// noGravity; the whole ×80 sequence mirrors call-for-call.
    #[test]
    fn w4_g62_the_lava_arm_rolls_next8_after_each_spawn() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(59, 50, 50, 1.0); // 1/50*80 = 1.6 -> 2 iterations
        s.alpha = 50;
        let mut rng = UnifiedRandom::new(23);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(23);
        let mut twin = DustPool::new();
        for _ in 0..2 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 6,
                2.0, -1.0, 50, Color::default(), 1.5,
            );
            if twin_rng.next_max(8) != 0 {
                twin.slot_mut(idx).no_gravity = true;
            }
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 2 — the IceSlime pair (`NPC.cs:86456-86476`): each
    /// iteration spawns dust 76 (noGravity) THEN dust 4 (frost tint,
    /// alpha 100) — the pair order is the stream order.
    #[test]
    fn w4_g62_the_ice_slime_pair_order_is_76_then_4() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(147, 30, 30, 1.0); // ×50 → 2 pairs (1/30·50 = 1.67 → 2 iterations)
        let mut rng = UnifiedRandom::new(29);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        // `NPC.cs:86460`: dmg 1 / lifeMax 30 * 50 = 1.67 -> two pairs.
        assert_eq!(live.len(), 4);
        for (i, d) in live.iter().enumerate() {
            assert_eq!(d.dust_type, if i % 2 == 0 { 76 } else { 4 });
            if i % 2 == 0 {
                assert!(d.no_gravity);
            } else {
                assert_eq!(d.alpha, 100);
                assert_eq!(d.color, Color::new(97, 200, 255, 100));
            }
        }
    }

    /// W4-g62 batch 2 — the Burning Sphere's every-strike burst
    /// (`NPC.cs:90780-90793`): 40 dusts even on the KILLING blow (no
    /// life gate), the reflected-velocity pair shape, the stream
    /// mirrors the 20 pairs exactly.
    #[test]
    fn w4_g62_the_burning_sphere_bursts_even_on_death() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(25, -3, 30, 33.0);
        s.vx = 4.0;
        s.vy = -2.0;
        let mut rng = UnifiedRandom::new(31);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(31);
        let mut twin = DustPool::new();
        for _ in 0..20 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 6,
                -0.8, 0.4, 100, Color::default(), 2.0,
            );
            let d = twin.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 2.0;
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 6,
                -0.8, 0.4, 100, Color::default(), 1.0,
            );
            twin.slot_mut(idx).velocity *= 2.0;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        assert_eq!(dust.slots().iter().filter(|d| d.active).count(), 40);
    }

    /// W4-g62 batch 2 — King Slime's ×300 bound (`NPC.cs:86802-86837`)
    /// and the hallow trio's velocity ×1.5 post-write (`:86605-86625`).
    #[test]
    fn w4_g62_king_slime_and_hallow_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let ks = snap(50, 2000, 2000, 20.0); // ×300 → 3
        let mut rng = UnifiedRandom::new(37);
        let mut dust = DustPool::new();
        replay_hit_dust(&ks, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 3);
        assert!(live.iter().all(|d| d.dust_type == 4 && d.alpha == 175));
        let il = snap(138, 180, 180, 36.0); // ×50 → 10
        let mut rng2 = UnifiedRandom::new(37);
        let mut dust2 = DustPool::new();
        replay_hit_dust(&il, &mut rng2, &mut dust2, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(37);
        let mut twin = DustPool::new();
        for _ in 0..10 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 71,
                0.0, 0.0, 200, Color::default(), 1.0,
            );
            twin.slot_mut(idx).velocity *= 1.5;
        }
        assert_eq!(rng2, twin_rng);
        assert_eq!(dust2.slots(), twin.slots());
    }

    /// W4-g62 batch 3 — the Water Sphere/Chaos Ball pair shapes
    /// (`NPC.cs:90794-90807`/`:90948-90961`): dust 172 at 1.2/0.6 and
    /// dust 27 at 2/1, every strike, the stream mirrors all 20 pairs.
    #[test]
    fn w4_g62_the_water_and_chaos_sphere_pairs() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, dt, sa, sb) in [(33, 172, 1.2f32, 0.6f32), (30, 27, 2.0, 1.0), (665, 27, 2.0, 1.0)] {
            let mut s = snap(t, 1, 30, 30.0);
            s.vx = -3.0;
            s.vy = 1.5;
            let mut rng = UnifiedRandom::new(41);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(41);
            let mut twin = DustPool::new();
            for _ in 0..20 {
                let idx = twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, dt,
                    0.6, -0.3, 100, Color::default(), sa,
                );
                let d = twin.slot_mut(idx);
                d.no_gravity = true;
                d.velocity *= 2.0;
                let idx = twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, dt,
                    0.6, -0.3, 100, Color::default(), sb,
                );
                twin.slot_mut(idx).velocity *= 2.0;
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
    }

    /// W4-g62 batch 3 — the Meteor Head's selector-then-pair order
    /// (`NPC.cs:90722-90755`): Next(2) BEFORE the first spawn, the
    /// dust-6 pair after; one iteration mirrors exactly.
    #[test]
    fn w4_g62_the_meteor_head_selector_rides_before_the_spawn() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(23, 50, 50, 1.0); // ×100 → 2
        s.vx = 5.0;
        s.vy = 2.0;
        let mut rng = UnifiedRandom::new(43);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(43);
        let mut twin = DustPool::new();
        for _ in 0..2 {
            let mut t = 25;
            if twin_rng.next_max(2) == 0 {
                t = 6;
            }
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, t,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 6,
                1.0, 0.4, 100, Color::default(), 2.0,
            );
            twin.slot_mut(idx).no_gravity = true;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 3 — the Fire Imp's own-velocity dust 6
    /// (`NPC.cs:90756-90765`): scale 2.5, alpha 100, noGravity.
    #[test]
    fn w4_g62_the_fire_imp_rides_its_own_velocity() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(24, 60, 60, 3.0); // ×100 → 5
        s.vx = -2.0;
        s.vy = 0.5;
        let mut rng = UnifiedRandom::new(47);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(47);
        let mut twin = DustPool::new();
        for _ in 0..5 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 6,
                -2.0, 0.5, 100, Color::default(), 2.5,
            );
            twin.slot_mut(idx).no_gravity = true;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 3 — the Fishron/Sharkron/WanderingEye live arms are
    /// the plain ×100 dust-5 shape (`NPC.cs:85369-85376`/`:85317-85339`/`:87656-87679`);
    /// the Wandering Eye's eye-pop latch flag is FALSE here (the
    /// capture computes the gate — the latched body's witness is
    /// `w4_g62_the_eye_pop_latch_spawns_one_gore_once`).
    #[test]
    fn w4_g62_the_blood_arms_share_the_dust5_shape() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for t in [370, 372, 373, 133] {
            let mut s = snap(t, 20, 100, 10.0); // ×100 → 10
            if t == 133 {
                // Below half, but the latch flag stays FALSE (the
                // capture computes it — this witness pins the dust
                // shape only; the latch body has its own witness).
                s.life = 20;
            }
            let mut rng = UnifiedRandom::new(53);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(53);
            let mut twin = DustPool::new();
            for _ in 0..10 {
                twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                    1.0, -1.0, 0, Color::default(), 1.0,
                );
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
    }

    /// W4-g62 batch 4 — the WoF/Hungry/Leech FLAT counts (`NPC.cs:88504-88515`
    /// 20, `:88556-88565`/`:88582-88591` 5): no dmg bound — a 1-damage hit and an
    /// overkill hit draw the same count.
    #[test]
    fn w4_g62_the_wof_family_counts_are_flat() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, want) in [(113, 20), (114, 20), (115, 5), (116, 5), (117, 5), (118, 5), (119, 5)] {
            for dmg in [1.0, 9999.0] {
                let s = snap(t, 100, 8000, dmg);
                let mut rng = UnifiedRandom::new(59);
                let mut dust = DustPool::new();
                replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
                assert_eq!(
                    dust.slots().iter().filter(|d| d.active).count(),
                    want,
                    "type {t} dmg {dmg}"
                );
            }
        }
    }

    /// W4-g62 batch 4 — the Wyvern's dust-16 post-writes (`NPC.cs:90082-90093`): scale 1.5 at spawn, velocity ×1.5, noGravity — the LIVE
    /// multiplier is 1.5, not the death half's 2.
    #[test]
    fn w4_g62_the_wyvern_live_multiplier_is_1_5() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(87, 4000, 4000, 80.0); // ×50 → 1
        let mut rng = UnifiedRandom::new(61);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(61);
        let mut twin = DustPool::new();
        let idx = twin.new_dust(
            &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 16,
            0.0, 0.0, 0, Color::default(), 1.5,
        );
        let d = twin.slot_mut(idx);
        d.velocity *= 1.5;
        d.no_gravity = true;
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 4 — the worm/boss dust-18 arms pass the NPC rows and
    /// the ×100/×50 bounds (`NPC.cs:88702-88717`/`:88768-88781`/`:88627-88647`/
    /// `:88736-88751`/`:88487-88503`/`:88414-88446`).
    #[test]
    fn w4_g62_the_worm_and_boss_bounds() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        // (type, mult, dust type)
        for (t, mult, dt) in [
            (4, 100.0, 5), (5, 50.0, 5), (10, 50.0, 5),
            (7, 100.0, 18), (13, 100.0, 18), (222, 100.0, 18),
        ] {
            let s = snap(t, 100, 100, 4.0);
            let want = hit_count(4.0, 100, mult);
            let mut rng = UnifiedRandom::new(67);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
    }

    /// W4-g62 batch 5 — the martian divisor (`NPC.cs:85413-85421`): the
    /// ×50 sits INSIDE the divisor — a full-lifeMax hit gives bound 0.02,
    /// so index 0 < 0.02 still draws 1 (not 0); a 50× lifeMax hit gives
    /// bound 1.0 → 1 too (NOT the ×mult arms' shape).
    #[test]
    fn w4_g62_the_martian_bound_divides_by_lifemax_times_50() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        // 382/390/383/385/386/389 emit dust 227; the Drone 388 and Probe
        // 399 reuse the martian divisor but the dust-226 Lerp shape
        // (`NPC.cs:85581-85612`/`:85613-85644`).
        for (t, ty) in [
            (382, 227),
            (390, 227),
            (383, 227),
            (385, 227),
            (386, 227),
            (389, 227),
            (388, 226),
            (399, 226),
        ] {
            let s = snap(t, 300, 300, 300.0); // 0.02 bound -> 1 (index 0 < 0.02)
            let mut rng = UnifiedRandom::new(71);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 1, "type {t}: the 0.02 bound still runs once");
            assert!(live.iter().all(|d| d.dust_type == ty), "type {t}");
            let big = snap(t, 300, 300, 15000.0); // 15000/15000 = 1 → 1
            let mut rng2 = UnifiedRandom::new(71);
            let mut dust2 = DustPool::new();
            replay_hit_dust(&big, &mut rng2, &mut dust2, &mut gore, &ctx, &world);
            assert_eq!(dust2.slots().iter().filter(|d| d.active).count(), 1, "type {t}");
            assert!(dust2.slots().iter().filter(|d| d.active).all(|d| d.dust_type == ty));
        }
    }

    /// W4-g62 batch 5 — the ForceBubble/Turret/Walker Lerp arm
    /// (`NPC.cs:85453-85560`): dust 226 at (-dir,-1), the position lerps
    /// 0.25 toward Centre, scale pinned 0.5 — the mirror replays the
    /// exact post-writes on the twin pool.
    #[test]
    fn w4_g62_the_martian_lerp_arm_mirrors_the_post_writes() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, mult) in [(384, 50.0), (387, 20.0), (520, 20.0)] {
            // 40 dusts: 384 `dmg/lifeMax*50`, 387/520 `dmg/lifeMax*20`
            // (`NPC.cs:85453` / `:85513` / `:85536`).
            let dmg = 40.0 * 1000.0 / mult;
            let s = snap(t, 1000, 1000, dmg);
            let mut rng = UnifiedRandom::new(73);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(73);
            let mut twin = DustPool::new();
            for _ in 0..40 {
                let idx = twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 226,
                    -1.0, -1.0, 0, Color::default(), 1.0,
                );
                let d = twin.slot_mut(idx);
                d.position.x += (112.0 - d.position.x) * 0.25;
                d.position.y += (109.0 - d.position.y) * 0.25;
                d.scale = 0.5;
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
    }

    /// W4-g62 batch 6 — the solar gated-child order (`NPC.cs:83828-84046`): the parent 241's internals draw FIRST, then the Next(4)
    /// gate; on a hit the child 6 spawns with the four post-writes. The
    /// 418 arm's gate is Next(2) (`:84017`) — twice the child rate.
    #[test]
    fn w4_g62_the_solar_child_gate_rides_after_the_parent() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, gate) in [(518, 4), (416, 4), (419, 4), (415, 4), (417, 4), (418, 2)] {
            let s = snap(t, 100, 100, 50.0); // ×20 → 10 iterations
            let mut rng = UnifiedRandom::new(79);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(79);
            let mut twin = DustPool::new();
            let mut children = 0;
            for _ in 0..10 {
                twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 241,
                    1.0, -1.0, 0, Color::default(), 1.0,
                );
                if twin_rng.next_max(gate) == 0 {
                    children += 1;
                    let idx = twin.new_dust(
                        &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 6,
                        0.0, 0.0, 0, Color::default(), 1.0,
                    );
                    let d = twin.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.5;
                    d.fade_in = 1.0;
                    d.velocity *= 3.0;
                }
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
            assert_eq!(
                dust.slots().iter().filter(|d| d.active && d.dust_type == 6).count(),
                children,
                "type {t}"
            );
        }
    }

    /// W4-g62 batch 7 — the Vortex rows (`NPC.cs:84098-84345`): the 229
    /// child, 426's ×50, 427's Next(2), and the Larva's gate-free live
    /// loop (a full-life hit draws exactly the parent count).
    #[test]
    fn w4_g62_the_vortex_rows_and_the_gate_free_larva() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, gate, mult) in [(426, 4, 50.0), (427, 2, 20.0), (429, 4, 20.0), (425, 4, 20.0)] {
            let s = snap(t, 100, 100, 50.0); // bound = 50/100·mult = mult/2 iterations
            let iters = hit_count(s.dmg, s.life_max, mult);
            let mut rng = UnifiedRandom::new(83);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(83);
            let mut twin = DustPool::new();
            for _ in 0..iters {
                twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 241,
                    1.0, -1.0, 0, Color::default(), 1.0,
                );
                if twin_rng.next_max(gate) == 0 {
                    let idx = twin.new_dust(
                        &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 229,
                        0.0, 0.0, 0, Color::default(), 1.0,
                    );
                    let d = twin.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.5;
                    d.fade_in = 1.0;
                    d.velocity *= 3.0;
                }
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
        // The Larva: NO gate draw — the stream is exactly 10 parent spawns.
        let larva = snap(428, 100, 100, 50.0); // ×20 → 10
        let mut rng = UnifiedRandom::new(83);
        let mut dust = DustPool::new();
        replay_hit_dust(&larva, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(83);
        let mut twin = DustPool::new();
        for _ in 0..10 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 241,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 8 — the Nebula rows (`NPC.cs:84346-84490`): dust 249 parent + 242
    /// child; 423 ×50 Next(4), 421/420 ×20 Next(2).
    #[test]
    fn w4_g62_the_nebula_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, gate, mult) in [(424, 4, 20.0), (423, 4, 50.0), (421, 2, 20.0), (420, 2, 20.0)] {
            let s = snap(t, 100, 100, 50.0); // mult/2 iterations
            let iters = hit_count(s.dmg, s.life_max, mult);
            let mut rng = UnifiedRandom::new(89);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(89);
            let mut twin = DustPool::new();
            for _ in 0..iters {
                twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 249,
                    1.0, -1.0, 0, Color::default(), 1.0,
                );
                if twin_rng.next_max(gate) == 0 {
                    let idx = twin.new_dust(
                        &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 242,
                        0.0, 0.0, 0, Color::default(), 1.0,
                    );
                    let d = twin.slot_mut(idx);
                    d.no_gravity = true;
                    d.scale = 1.5;
                    d.fade_in = 1.0;
                    d.velocity *= 3.0;
                }
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
    }

    /// W4-g62 batch 9 — the Stardust Cell ring (`NPC.cs:84491-84514`):
    /// bound 10 + dmg/10 (no lifeMax), the DEAD vector draws consumed
    /// per iteration, the re-anchor + velocity + scale draws mirror.
    #[test]
    fn w4_g62_the_stardust_cell_ring_mirrors_the_dead_draws() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(405, 100, 100, 25.0); // bound 12.5 → 13 iterations
        s.w = 40;
        s.cx = 120.0;
        s.cy = 110.0;
        s.scale = 1.3;
        let mut rng = UnifiedRandom::new(97);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(97);
        let mut twin = DustPool::new();
        for i in 0..13u32 {
            let num161 = 40 / 4;
            let _ = twin_rng.next_double();
            let _ = twin_rng.next_range(24, 41);
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(120.0 - 10.0, 110.0 - 10.0),
                20, 20, 229, 0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = twin.slot_mut(idx);
            let off = Vec2::new(d.position.x - 120.0, d.position.y - 110.0);
            let sq = off.x * off.x + off.y * off.y;
            let inv = 1.0f32 / ((sq as f64).sqrt() as f32);
            let n = off * inv;
            d.position = Vec2::new(120.0 + n.x * 10.0 * 1.3 - 4.0, 110.0 + n.y * 10.0 * 1.3 - 4.0);
            if i < 30 {
                let vlen = d.velocity.length();
                d.velocity = n * vlen * 2.0;
            } else {
                d.velocity = (n * 2.0) * twin_rng.next_range(45, 91) as f32 / 10.0;
            }
            d.no_gravity = true;
            d.scale = 0.7 + twin_rng.next_float();
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 9 — the Stardust dust-17 arms (`NPC.cs:84561-84755`
    /// etc.): the child carries ONLY noGravity; 407's parent is scale
    /// 0.75 Transparent, its gate Next(2); 410's bound ×10.
    #[test]
    fn w4_g62_the_stardust_17_arms() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, mult, gate, pscale) in
            [(409, 50.0, 4, 1.0f32), (410, 10.0, 4, 1.0), (407, 50.0, 2, 0.75), (411, 20.0, 4, 1.0)]
        {
            let s = snap(t, 100, 100, 50.0);
            let iters = hit_count(s.dmg, s.life_max, mult);
            let mut rng = UnifiedRandom::new(101);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(101);
            let mut twin = DustPool::new();
            for _ in 0..iters {
                twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 17,
                    1.0, -1.0, 0, Color::TRANSPARENT, pscale,
                );
                if twin_rng.next_max(gate) == 0 {
                    let idx = twin.new_dust(
                        &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 229,
                        0.0, 0.0, 0, Color::default(), 1.0,
                    );
                    twin.slot_mut(idx).no_gravity = true;
                }
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
    }

    /// W4-g62 batch 10 — the sandwalker gate (`NPC.cs:84863`): the
    /// Next(4) draws for 524 TOO (the `&& child > 0` short-circuits
    /// AFTER the draw) — 524's stream carries the gate but no child.
    #[test]
    fn w4_g62_the_524_gate_draws_without_a_child() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(524, 100, 100, 50.0); // ×20 → 10
        let mut rng = UnifiedRandom::new(103);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(103);
        let mut twin = DustPool::new();
        for _ in 0..10 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
            let _ = twin_rng.next_max(4); // drawn, never spawns for 524
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        assert!(dust.slots().iter().filter(|d| d.active).all(|d| d.dust_type == 5));
        // 525's child (75) rides the same gate with the four writes.
        let c = snap(525, 100, 100, 50.0);
        let mut rng2 = UnifiedRandom::new(103);
        let mut dust2 = DustPool::new();
        replay_hit_dust(&c, &mut rng2, &mut dust2, &mut gore, &ctx, &world);
        let mut twin_rng2 = UnifiedRandom::new(103);
        let mut twin2 = DustPool::new();
        for _ in 0..10 {
            twin2.new_dust(
                &mut twin_rng2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
            if twin_rng2.next_max(4) == 0 {
                let idx = twin2.new_dust(
                    &mut twin_rng2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 75,
                    0.0, 0.0, 0, Color::default(), 1.0,
                );
                let d = twin2.slot_mut(idx);
                d.no_gravity = true;
                d.scale = 1.5;
                d.fade_in = 1.0;
                d.velocity *= 3.0;
            }
        }
        assert_eq!(rng2, twin_rng2);
        assert_eq!(dust2.slots(), twin2.slots());
    }

    /// W4-g62 batch 10 — the Djinn's live post-writes (`NPC.cs:84967-84990`): ×2 NOT the death ×2+fadeIn; the sharks' alpha-100 dust
    /// 250 ×30; the tomb crawlers' dust 237 ×100.
    #[test]
    fn w4_g62_the_djinn_shark_and_crawler_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let dj = snap(533, 100, 100, 4.0); // ×50 → 2
        let mut rng = UnifiedRandom::new(107);
        let mut dust = DustPool::new();
        replay_hit_dust(&dj, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(107);
        let mut twin = DustPool::new();
        for _ in 0..2 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 27,
                0.0, 0.0, 50, Color::default(), 1.5,
            );
            let d = twin.slot_mut(idx);
            d.velocity *= 2.0;
            d.no_gravity = true;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        for (t, dt, mult, alpha) in [(530, 250, 30.0, 100), (532, 5, 50.0, 100), (477, 237, 100.0, 0), (460, 5, 100.0, 0)] {
            let s = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r = UnifiedRandom::new(109);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt && d.alpha == alpha), "type {t}");
        }
    }

    /// W4-g62 batch 11 — the ×150 groups and the dust-137/0 rows
    /// (`NPC.cs:87777-88032`).
    #[test]
    fn w4_g62_the_batch11_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, dt, mult) in [
            (252, 5, 100.0), (489, 5, 100.0), (534, 5, 100.0), (490, 5, 100.0),
            (65, 5, 150.0), (542, 5, 150.0), (692, 5, 150.0),
            (195, 5, 150.0), (198, 5, 150.0),
            (206, 137, 150.0), (342, 0, 100.0), (338, 5, 100.0), (340, 5, 100.0),
        ] {
            let s = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r = UnifiedRandom::new(113);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
    }

    /// W4-g62 batch 12 — the town-NPC arms are the ×100 dust-5 shape
    /// (`NPC.cs:89430-89558` etc.); the Princess 663 is NOT in this group (her
    /// own `:89559` arm lands with the next batch — a live 663 snapshot
    /// currently emits nothing, the documented pending row).
    #[test]
    fn w4_g62_the_town_arms_share_the_dust5_shape() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for t in [17, 18, 19, 38, 20, 207, 208, 227, 228, 22] {
            let s = snap(t, 250, 250, 25.0); // ×100 → 10
            let mut r = UnifiedRandom::new(127);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 10, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == 5), "type {t}");
        }
    }

    /// W4-g62 batch 13 — the Mimic's ai[3] selector (`NPC.cs:89921-89953`): 2 → dust 10, 3 → dust 37, else 7; the DD2 skeletons'
    /// scale-1.1 post-write; the Ice Elemental / Pigron trio's ×1.5 velocity.
    #[test]
    fn w4_g62_the_mimic_selector_and_the_batch13_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (ai3, want) in [(0.0f32, 7), (2.0, 10), (3.0, 37), (1.0, 7)] {
            let mut s = snap(85, 500, 500, 20.0); // ×50 → 2
            s.ai3 = ai3;
            let mut r = UnifiedRandom::new(131);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 2, "ai3 {ai3}");
            assert!(live.iter().all(|d| d.dust_type == want), "ai3 {ai3}");
        }
        // The DD2 skeleton: scale pinned 1.1, noGravity.
        let sk = snap(277, 100, 100, 10.0); // ×100 → 10
        let mut r = UnifiedRandom::new(131);
        let mut p = DustPool::new();
        replay_hit_dust(&sk, &mut r, &mut p, &mut gore, &ctx, &world);
        let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 10);
        assert!(live.iter().all(|d| d.dust_type == 174 && d.scale == 1.1 && d.no_gravity));
        // The Ice Elemental / Pigron trio: (type, dust) rows, ×50, scale 1.5 spawn.
        for (t, dt) in [(169, 92), (170, 54), (180, 54), (171, 16)] {
            let s = snap(t, 100, 100, 10.0); // ×50 → 5
            let mut r2 = UnifiedRandom::new(131);
            let mut p2 = DustPool::new();
            replay_hit_dust(&s, &mut r2, &mut p2, &mut gore, &ctx, &world);
            let live2: Vec<_> = p2.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live2.len(), 5, "type {t}");
            assert!(live2.iter().all(|d| d.dust_type == dt && d.no_gravity), "type {t}");
        }
    }

    /// W4-g62 batch 14 — the Cursed Skull pair (`NPC.cs:90318-90333`):
    /// dust 15 then dust 26 per iteration, both noLight ×1.3, the first
    /// also noGravity — the full mirror on one iteration.
    #[test]
    fn w4_g62_the_cursed_skull_pair_mirrors() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(34, 100, 100, 10.0 / 3.0); // ×30 → 1
        s.vx = 3.0;
        s.vy = -1.0;
        let mut rng = UnifiedRandom::new(137);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(137);
        let mut twin = DustPool::new();
        for _ in 0..1 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 15,
                -0.6, 0.2, 100, Color::default(), 1.8,
            );
            let d = twin.slot_mut(idx);
            d.no_light = true;
            d.no_gravity = true;
            d.velocity *= 1.3;
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 26,
                -0.6, 0.2, 0, Color::default(), 0.9,
            );
            let d = twin.slot_mut(idx);
            d.no_light = true;
            d.velocity *= 1.3;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 14 — the mummy/wraith/spore ×2-velocity rows and the
    /// 316/330 grey noGravity, 662's own-velocity 1.4 scale.
    #[test]
    fn w4_g62_the_batch14_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, dt, mult, alpha) in [
            (78, 31, 50.0, 0), (82, 54, 50.0, 50), (250, 54, 50.0, 50),
            (315, 54, 50.0, 50), (254, 165, 50.0, 50), (261, 165, 50.0, 50),
            (316, 192, 100.0, 100), (39, 26, 50.0, 0),
        ] {
            let s = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r = UnifiedRandom::new(139);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt && d.alpha == alpha), "type {t}");
            if dt != 26 {
                assert!(live.iter().all(|d| d.no_gravity), "type {t}");
            }
        }
        // 662: own velocity, scale pinned 1.4.
        let mut s = snap(662, 100, 100, 5.0); // ×100 → 5
        s.vx = 1.5;
        s.vy = -0.5;
        let mut r = UnifiedRandom::new(139);
        let mut p = DustPool::new();
        replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
        let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 5);
        assert!(live.iter().all(|d| d.dust_type == 180 && d.scale == 1.4 && d.no_gravity));
    }

    /// W4-g62 batch 15 — the confetti slime's full draw sequence
    /// (`NPC.cs:85834-85857`): 10 × (type arg + internals + 2 jitter
    /// draws) then 5 × 3 gore-sibling draws, THEN the gel loop.
    #[test]
    fn w4_g62_the_confetti_burst_precedes_the_gel() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(1, 25, 25, 2.5); // gel ×100 → 10
        s.ai1 = 1345.0;
        s.color = Color::new(0, 80, 255, 100);
        let mut rng = UnifiedRandom::new(149);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        assert_eq!(
            gore.slots().iter().filter(|g| g.active).count(),
            5,
            "the five confetti bodies emit (W7 c0855 B4)"
        );
        let mut twin_rng = UnifiedRandom::new(149);
        let mut twin = DustPool::new();
        for _ in 0..10 {
            let t = twin_rng.next_range(139, 143);
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, t,
                0.0, -10.0, 0, Color::default(), 1.2,
            );
            let d = twin.slot_mut(idx);
            d.scale *= 1.0 + twin_rng.next_range(-30, 31) as f32 * 0.01;
            d.velocity.x += twin_rng.next_range(-50, 51) as f32 * 0.05;
        }
        for _ in 0..5 {
            let _ = twin_rng.next_range(276, 283);
            // `Gore.NewGore`'s own two kicks (`Gore.cs:1401-1402`).
            let _ = twin_rng.next_range(10, 31);
            let _ = twin_rng.next_range(-20, 21);
            let _ = twin_rng.next_range(-20, 21); // `:85854` scale jitter
            let _ = twin_rng.next_range(-50, 51); // `:85855` velocity
        }
        for _ in 0..10 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 4,
                1.0, -1.0, 0, Color::new(0, 80, 255, 100), 1.0,
            );
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // A plain slime (ai1 != 1345) draws NO confetti/gore draws.
        let plain = snap(1, 25, 25, 2.5);
        let mut r2 = UnifiedRandom::new(149);
        let mut p2 = DustPool::new();
        replay_hit_dust(&plain, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let mut t2 = UnifiedRandom::new(149);
        let mut q2 = DustPool::new();
        for _ in 0..10 {
            q2.new_dust(
                &mut t2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 4,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(r2, t2);
        assert_eq!(p2.slots(), q2.slots());
    }

    /// W4-g62 batch 15 — the pillar tints and the moon-boss scale rows
    /// (`NPC.cs:85781-85814`/`:85815-85831`/`:85891-85909`/`:85910-86058`).
    #[test]
    fn w4_g62_the_pillar_tints_and_moon_scales() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, tint) in [
            (333, Color::new(73, 147, 221, 200)),
            (334, Color::new(24, 146, 79, 200)),
            (335, Color::new(194, 46, 50, 200)),
            (336, Color::new(228, 200, 1, 200)),
        ] {
            let s = snap(t, 100, 100, 5.0); // ×100 → 5
            let mut r = UnifiedRandom::new(151);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 5, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == 4 && d.alpha == 150 && d.color == tint), "type {t}");
        }
        // (type, dust type) — the scale rides the pool's jitter × row.
        for (t, dt) in [(305, 194), (327, 189), (325, 191), (344, 196), (326, 191), (304, 189), (352, 67), (537, 32)] {
            let s = snap(t, 100, 100, 5.0);
            let mut r = UnifiedRandom::new(151);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 5, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
            if t == 352 {
                assert!(live.iter().all(|d| d.no_gravity));
            }
        }
    }

    /// W4-g62 batch 16 — the Plantera-hook selector (`NPC.cs:88304-88323`): 262 above half life draws Next(3) per iteration (!=0 →
    /// 166, else 167); at/below half NO draw, always 167; 263/264 never
    /// draw the gate. The half is INTEGER (`lifeMax / 2`).
    #[test]
    fn w4_g62_the_plantera_hook_gate_is_half_life_integer() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        // Above half: the gate draws.
        let s = snap(262, 60, 100, 5.0); // ×100 → 5
        let mut rng = UnifiedRandom::new(157);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(157);
        let mut twin = DustPool::new();
        for _ in 0..5 {
            let t = if twin_rng.next_max(3) != 0 { 166 } else { 167 };
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, t,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // At exactly half (50 of 100): NO gate draw, all 167.
        let half = snap(262, 50, 100, 5.0);
        let mut r2 = UnifiedRandom::new(157);
        let mut p2 = DustPool::new();
        replay_hit_dust(&half, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let mut t2 = UnifiedRandom::new(157);
        let mut q2 = DustPool::new();
        for _ in 0..5 {
            q2.new_dust(
                &mut t2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 167,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(r2, t2);
        assert_eq!(p2.slots(), q2.slots());
        // 263/264: same gate-free shape.
        for t in [263, 264] {
            let s3 = snap(t, 90, 100, 5.0);
            let mut r3 = UnifiedRandom::new(157);
            let mut p3 = DustPool::new();
            replay_hit_dust(&s3, &mut r3, &mut p3, &mut gore, &ctx, &world);
            assert_eq!(r3, t2, "type {t} draws no gate");
        }
    }

    /// W4-g62 batch 16 — the tinted/scaled simple rows.
    #[test]
    fn w4_g62_the_batch16_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, dt, mult) in [
            (122, 72, 50.0), (75, 55, 50.0), (302, 192, 100.0),
            (245, 148, 100.0), (204, 4, 100.0), (225, 4, 100.0),
            (243, 161, 150.0), (141, 4, 100.0), (143, 76, 100.0),
        ] {
            let s = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r = UnifiedRandom::new(163);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
    }

    /// W4-g62 batch 17 — the Truffle Worm bursts on EVERY strike (no
    /// life gate, `NPC.cs:86360-86369`), FLAT 6 regardless of dmg; the 154
    /// arm's ×0.2 velocity brake.
    #[test]
    fn w4_g62_the_truffle_worm_and_154_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for life in [5, 0, -3] {
            let s = snap(374, life, 5, 1.0);
            let mut r = UnifiedRandom::new(167);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 6, "life {life}");
            assert!(live.iter().all(|d| d.dust_type == 165 && d.no_gravity && d.alpha == 50));
        }
        let mut s = snap(154, 100, 100, 10.0); // ×50 → 5
        s.vx = 2.0;
        s.vy = -1.0;
        let mut r = UnifiedRandom::new(167);
        let mut p = DustPool::new();
        replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
        let mut tr = UnifiedRandom::new(167);
        let mut tp = DustPool::new();
        for _ in 0..5 {
            let idx = tp.new_dust(
                &mut tr, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 67,
                2.0, -1.0, 90, Color::default(), 1.5,
            );
            let d = tp.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 0.2;
        }
        assert_eq!(r, tr);
        assert_eq!(p.slots(), tp.slots());
        // The Man Eater row: dust 40 scale 1.2 with the NPC rows.
        let me = snap(43, 100, 100, 5.0);
        let mut r2 = UnifiedRandom::new(167);
        let mut p2 = DustPool::new();
        replay_hit_dust(&me, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let live: Vec<_> = p2.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 5);
        assert!(live.iter().all(|d| d.dust_type == 40));
    }

    /// W4-g62 batch 18 — the 472 per-dust gate (`NPC.cs:90885-90911`):
    /// Next(3) AFTER the internals, alpha 100 written unconditionally;
    /// the corruption trio's LIVE arm has no velocity ×2.
    #[test]
    fn w4_g62_the_472_gate_and_the_corruption_trio() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(472, 100, 100, 5.0); // ×100 → 5
        let mut rng = UnifiedRandom::new(173);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(173);
        let mut twin = DustPool::new();
        for _ in 0..5 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
            let d = twin.slot_mut(idx);
            if twin_rng.next_max(3) != 0 {
                d.no_gravity = true;
            }
            d.alpha = 100;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // The corruption trio: dust 31 scale 1.5 noGravity, velocity
        // UNMULTIPLIED (the spawn jitter only).
        let c = snap(83, 100, 100, 10.0); // ×50 → 5
        let mut r2 = UnifiedRandom::new(173);
        let mut p2 = DustPool::new();
        replay_hit_dust(&c, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let mut t2 = UnifiedRandom::new(173);
        let mut q2 = DustPool::new();
        for _ in 0..5 {
            let idx = q2.new_dust(
                &mut t2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 31,
                0.0, 0.0, 0, Color::default(), 1.5,
            );
            q2.slot_mut(idx).no_gravity = true;
        }
        assert_eq!(r2, t2);
        assert_eq!(p2.slots(), q2.slots());
    }

    /// W4-g62 batch 19 — the bound-NPC/misc rows are the ×100 dust-5
    /// shape; 236/237 are the plain dust-18 shape.
    #[test]
    fn w4_g62_the_batch19_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for t in [239, 240, 241, 242, 105, 106, 107, 108, 123, 124, 550, 588, 589, 229, 142] {
            let s = snap(t, 250, 250, 25.0);
            let mut r = UnifiedRandom::new(179);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 10, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == 5), "type {t}");
        }
        for t in [236, 237] {
            let s = snap(t, 250, 250, 25.0);
            let mut r = UnifiedRandom::new(179);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 10, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == 18 && d.alpha == 0), "type {t}");
        }
    }

    /// W4-g62 batch 20 — the last simple rows: 160 is dust 26, 220/221
    /// are ×50 dust 151 scale 0.7, the rest the ×100 dust-5 shape.
    #[test]
    fn w4_g62_the_batch20_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for t in [178, 353, 354, 37, 54, 209, 212, 216, 61, 301] {
            let s = snap(t, 250, 250, 25.0);
            let mut r = UnifiedRandom::new(181);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 10, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == 5), "type {t}");
        }
        let s = snap(160, 250, 250, 25.0);
        let mut r = UnifiedRandom::new(181);
        let mut p = DustPool::new();
        replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
        assert!(p.slots().iter().filter(|d| d.active).all(|d| d.dust_type == 26));
        let s2 = snap(220, 100, 100, 10.0); // ×50 → 5
        let mut r2 = UnifiedRandom::new(181);
        let mut p2 = DustPool::new();
        replay_hit_dust(&s2, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let live: Vec<_> = p2.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 5);
        assert!(live.iter().all(|d| d.dust_type == 151));
    }

    /// W4-g62 batch 21 — the DD2 roster's ×20 rows: dust 5 for the
    /// goblins/kobolds, 236 for 566/567, 273 for 576/577.
    #[test]
    fn w4_g62_the_dd2_roster_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for t in [552, 561, 555, 551, 572, 574, 570, 568, 558, 564, 578] {
            let s = snap(t, 100, 100, 25.0); // ×20 → 5
            let mut r = UnifiedRandom::new(191);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 5, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == 5), "type {t}");
        }
        for (t, dt) in [(566, 236), (576, 273)] {
            let s = snap(t, 100, 100, 25.0);
            let mut r = UnifiedRandom::new(191);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 5, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
    }

    /// W4-g62 batch 22 — the Sand Elemental pair (541,
    /// `NPC.cs:83594-83616`): two 268 spawns per iteration, the ×0.7
    /// byte-truncated tint, the five post-writes (the DD2 Ogre 576/577
    /// is the single dust-273 arm, `NPC.cs:83415-83451`); the Empress's
    /// Next(2) rides BEFORE the spawn; 690 bursts FLAT 10 even on death.
    #[test]
    fn w4_g62_the_sand_elemental_pair_and_the_empress_selector() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(541, 100, 100, 0.5); // ×200 → 1 iteration = 2 dusts
        let mut rng = UnifiedRandom::new(193);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(193);
        let mut twin = DustPool::new();
        for _ in 0..2 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 268,
                0.0, 0.0, 0, Color::default(), 1.0,
            );
            let d = twin.slot_mut(idx);
            d.color = Color::new(155, 75, 33, 178);
            d.no_gravity = true;
            d.scale = 1.5;
            d.fade_in = 0.7;
            d.velocity *= 3.0;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // The Empress: the selector draw precedes each spawn.
        let e = snap(636, 100, 100, 5.0); // ×100 → 5
        let mut r2 = UnifiedRandom::new(193);
        let mut p2 = DustPool::new();
        replay_hit_dust(&e, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let mut t2 = UnifiedRandom::new(193);
        let mut q2 = DustPool::new();
        for _ in 0..5 {
            let t = if t2.next_max(2) == 0 { 67 } else { 69 };
            q2.new_dust(
                &mut t2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, t,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(r2, t2);
        assert_eq!(p2.slots(), q2.slots());
        // 690: FLAT 10 dust 1 scale 1.2, even on a dead snapshot.
        let d690 = snap(690, -1, 10, 1.0);
        let mut r3 = UnifiedRandom::new(193);
        let mut p3 = DustPool::new();
        replay_hit_dust(&d690, &mut r3, &mut p3, &mut gore, &ctx, &world);
        let live: Vec<_> = p3.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 10);
        assert!(live.iter().all(|d| d.dust_type == 1));
    }

    /// W4-g62 batch 23 — the fairy Lerp-arg draw (`NPC.cs:83737-83759`): the
    /// NextFloat rides BEFORE the spawn internals, the tint is the
    /// per-type named-colour lerp, the box is the 8×8 centre box.
    #[test]
    fn w4_g62_the_fairy_lerp_arg_precedes_the_spawn() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(583, 100, 100, 2.0); // ×50 → 1
        let mut rng = UnifiedRandom::new(197);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(197);
        let mut twin = DustPool::new();
        let t = twin_rng.next_float();
        let ch = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
        let tint = Color::new(
            ch(255, 255), ch(105, 182), ch(180, 193), ch(255, 255),
        );
        let idx = twin.new_dust_direct(
            &mut twin_rng, &ctx, &world, Vec2::new(112.0 - 2.0, 109.0 - 2.0), 8, 8, 278,
            0.0, 0.0, 200, tint, 0.65,
        );
        twin.slot_mut(idx).no_gravity = true;
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // The Cultist: dust 5 scale 1.5 ×1.5 noGravity; 454-459 dust 16.
        for (t, dt, mult) in [(439, 5, 100.0), (454, 16, 50.0)] {
            let s2 = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r2 = UnifiedRandom::new(197);
            let mut p2 = DustPool::new();
            replay_hit_dust(&s2, &mut r2, &mut p2, &mut gore, &ctx, &world);
            let live: Vec<_> = p2.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt && d.no_gravity), "type {t}");
        }
    }

    /// W4-g62 batch 24 — the butterfly offset rows (`NPC.cs:87031-
    /// 87073`): 86+(type-base) below the last id, 138 at it; the
    /// ×30/×20 bounds.
    #[test]
    fn w4_g62_the_butterfly_offsets_and_critter_bounds() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, dt) in [(646, 86), (647, 87), (651, 91), (652, 138), (639, 86), (644, 91), (645, 138)] {
            let s = snap(t, 100, 100, 10.0); // ×20 → 2
            let mut r = UnifiedRandom::new(199);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 2, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
        for (t, dt, mult) in [(153, 5, 30.0), (177, 5, 30.0), (494, 5, 30.0), (498, 5, 30.0), (611, 5, 30.0), (624, 5, 20.0), (628, 3, 20.0)] {
            let s = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r = UnifiedRandom::new(199);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
    }

    /// W4-g62 batch 25 — the critter ×20 rows: the big group dust 5,
    /// 687/685 the 16/0 pair, 607/688 dust 45, scorpions dust 203.
    #[test]
    fn w4_g62_the_batch25_rows() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, dt) in [
            (46, 5), (303, 5), (540, 5), (671, 5), (148, 5), (470, 5),
            (361, 5), (362, 5), (687, 16), (685, 0), (607, 45), (688, 45),
            (366, 203), (367, 203),
        ] {
            let s = snap(t, 100, 100, 25.0); // ×20 → 5
            let mut r = UnifiedRandom::new(211);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len(), 5, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
    }

    /// W4-g62 batch 26 — the antlion multiplier override (`NPC.cs:87680-
    /// 87688`): 582 rides ×30, the rest ×100; the spectral group passes
    /// this.alpha.
    #[test]
    fn w4_g62_the_antlion_override_and_spectral_alpha() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, want) in [(69, 10u32), (582, 3)] {
            let s = snap(t, 100, 100, 10.0);
            let mut r = UnifiedRandom::new(223);
            let mut p = DustPool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
            let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == 250), "type {t}");
        }
        let mut s = snap(173, 100, 100, 5.0);
        s.alpha = 77;
        let mut r = UnifiedRandom::new(223);
        let mut p = DustPool::new();
        replay_hit_dust(&s, &mut r, &mut p, &mut gore, &ctx, &world);
        assert!(p.slots().iter().filter(|d| d.active).all(|d| d.alpha == 77 && d.dust_type == 5));
        // The bird/holiday ×20 rows.
        for t in [602, 608, 348, 351, 350, 47, 464] {
            let s2 = snap(t, 100, 100, 25.0);
            let mut r2 = UnifiedRandom::new(223);
            let mut p2 = DustPool::new();
            replay_hit_dust(&s2, &mut r2, &mut p2, &mut gore, &ctx, &world);
            assert_eq!(p2.slots().iter().filter(|d| d.active).count(), 5, "type {t}");
        }
    }

    /// W4-g62 batch 27 — the Vile Spit's post-spawn Next(2) branch
    /// (`NPC.cs:86515-86532`): 0 → scale ×0.6 ONLY (continue), else
    /// velocity ×1.4 + noGravity; FLAT 20 even on death, the y+2 box.
    #[test]
    fn w4_g62_the_vile_spit_branch_mirrors() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(112, -5, 100, 10.0);
        let mut rng = UnifiedRandom::new(227);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(227);
        let mut twin = DustPool::new();
        for _ in 0..20 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 102.0), 24, 18, 18,
                0.0, 0.0, 100, Color::default(), 2.0,
            );
            let d = twin.slot_mut(idx);
            if twin_rng.next_max(2) == 0 {
                d.scale *= 0.6;
                continue;
            }
            d.velocity *= 1.4;
            d.no_gravity = true;
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // The saucer Lerp arm + the martian-divisor rows.
        let sc = snap(392, 100, 100, 50.0); // ×20 → 10
        let mut r2 = UnifiedRandom::new(227);
        let mut p2 = DustPool::new();
        replay_hit_dust(&sc, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let live: Vec<_> = p2.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 10);
        assert!(live.iter().all(|d| d.dust_type == 228 && d.scale == 0.5));
        let sx = snap(391, 300, 300, 15000.0); // divisor → 1
        let mut r3 = UnifiedRandom::new(227);
        let mut p3 = DustPool::new();
        replay_hit_dust(&sx, &mut r3, &mut p3, &mut gore, &ctx, &world);
        assert_eq!(p3.slots().iter().filter(|d| d.active).count(), 1);
        assert!(p3.slots().iter().filter(|d| d.active).all(|d| d.dust_type == 227));
    }

    /// W4-g62 batch 28 — the Solar Flare's every-strike sequence
    /// (`NPC.cs:84047-84062`): 20 × (spawn, ×3, NextFloat scale add,
    /// Next(2) gate, optional 259 sibling), even on death.
    #[test]
    fn w4_g62_the_solar_flare_sequence_mirrors() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(516, -2, 100, 5.0);
        let mut rng = UnifiedRandom::new(229);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(229);
        let mut twin = DustPool::new();
        for _ in 0..20 {
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 6,
                2.5, -2.5, 0, Color::default(), 1.0,
            );
            let d = twin.slot_mut(idx);
            d.velocity *= 3.0;
            d.scale += twin_rng.next_float();
            if twin_rng.next_max(2) == 0 {
                let sib = twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 259,
                    2.5, -2.5, 0, Color::default(), 1.0,
                );
                twin.slot_mut(sib).no_gravity = true;
            }
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 28 — the Rainbow Slime's gated shimmer
    /// (`NPC.cs:82821-82875`): the Next(5) gate per iteration, the hsl
    /// colour, the two circular draws, the clone sibling. A seed whose
    /// first Next(5) hits pins the full sequence.
    #[test]
    fn w4_g62_the_rainbow_slime_gated_shimmer() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        // One iteration: dmg/lifeMax·100 = 1.
        let s = snap(661, 100, 100, 1.0);
        // Find a seed whose first Next(5) == 0.
        let seed = (1..500).find(|&v| UnifiedRandom::new(v).next_max(5) == 0).unwrap();
        let mut rng = UnifiedRandom::new(seed as i32);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(seed as i32);
        let mut twin = DustPool::new();
        assert_eq!(twin_rng.next_max(5), 0);
        let hsl = tr_core::tile_light::hsl_to_rgb(0.0, 1.0, 0.5);
        let tint = Color::new(
            (hsl[0] * 255.0 * 0.5) as u8, (hsl[1] * 255.0 * 0.5) as u8,
            (hsl[2] * 255.0 * 0.5) as u8, 127,
        );
        let idx = twin.new_dust(
            &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 267,
            0.0, 0.0, 0, tint, 1.0,
        );
        let angle = (std::f32::consts::TAU * twin_rng.next_float()) as f64;
        let unit = Vec2::new(angle.cos() as f32, angle.sin() as f32);
        let circ = unit * Vec2::new(24.0, 18.0) * twin_rng.next_float();
        let d = twin.slot_mut(idx);
        d.position = Vec2::new(112.0 + circ.x, 109.0 + circ.y);
        d.velocity = d.position - Vec2::new(112.0, 109.0);
        d.no_gravity = true;
        d.fade_in = 0.6 + twin_rng.next_float() * 0.7;
        d.scale = 0.35;
        let sib = twin.clone_dust(&mut twin_rng, &ctx, &world, idx);
        let sd = twin.slot_mut(sib);
        sd.scale /= 2.0;
        sd.fade_in *= 0.85;
        sd.color = Color::new(127, 127, 127, 127);
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 28 (re-derived per e5 research/351 §4) — the Queen
    /// minion LIVE gate: a dead snapshot draws NOTHING (the 40-count
    /// death halves are g60's); 667's live 3-gore twin EMITS 3×(2 kicks
    /// + 2 overwrite draws) before the dust loop; 676's velocity adds.
    #[test]
    fn w4_g62_the_queen_minion_live_gate_and_667_draws() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let dead = snap(658, 0, 100, 10.0);
        let mut rng = UnifiedRandom::new(233);
        let twin = UnifiedRandom::new(233);
        let mut dust = DustPool::new();
        replay_hit_dust(&dead, &mut rng, &mut dust, &mut gore, &ctx, &world);
        assert_eq!(rng, twin, "the death halves are g60's");
        assert!(dust.slots().iter().all(|d| !d.active));
        // 667 live: 3 × (2 NewGore kicks + 2 overwrite draws) then
        // 7 × (spawn + Next(3)) — the +6-draw EMIT-AT-WIRING fix
        // (e5 research/351 §4, the fifth hit-half site `NPC.cs:83065-83069`).
        let s = snap(667, 100, 100, 10.0);
        let mut r2 = UnifiedRandom::new(233);
        let mut p2 = DustPool::new();
        let mut g2 = GorePool::new();
        replay_hit_dust(&s, &mut r2, &mut p2, &mut g2, &ctx, &world);
        let mut t2 = UnifiedRandom::new(233);
        let mut q2 = DustPool::new();
        let mut h2 = GorePool::new();
        for _ in 0..3 {
            // `NPC.cs:83067` — kicks FIRST at (position.X, Center.Y - 10f).
            let idx = h2.new_gore(&mut t2, &world, Vec2::new(100.0, 99.0), Vec2::ZERO, 1218, 1.0);
            // `NPC.cs:83068` — the ×2 / −(2.5+…) overwrite (hit_dir = 1).
            let x = t2.next_range(1, 10) as f32 * 0.3 * 2.0;
            let y = 0.0 - (2.5 + t2.next_max(4) as f32 * 0.3);
            h2.slot_mut(idx).velocity = Vec2::new(x, y);
        }
        for _ in 0..7 {
            let idx = q2.new_dust(
                &mut t2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 10,
                2.0, -1.0, 80, Color::default(), 1.1,
            );
            if t2.next_max(3) != 0 {
                q2.slot_mut(idx).no_gravity = true;
            }
        }
        assert_eq!(r2, t2);
        assert_eq!(p2.slots(), q2.slots());
        assert_eq!(g2.slots(), h2.slots());
        assert_eq!(g2.slots().iter().filter(|g| g.active).count(), 3);
        // 676 live: FLAT 8 dust 310, the velocity ×1.5 + 0.1·vel add.
        let mut s3 = snap(676, 100, 100, 10.0);
        s3.vx = 2.0;
        s3.vy = -1.0;
        let mut r3 = UnifiedRandom::new(233);
        let mut p3 = DustPool::new();
        replay_hit_dust(&s3, &mut r3, &mut p3, &mut gore, &ctx, &world);
        let live: Vec<_> = p3.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 8);
        assert!(live.iter().all(|d| d.dust_type == 310 && d.alpha == 80));
    }

    /// W4-g62 batch 28 — 521's Direct burst (`NPC.cs:82876-82898`):
    /// ×200 dust 228 at (6·dir, vy), Transparent, scale 3, ×5 noGravity.
    #[test]
    fn w4_g62_the_521_direct_burst() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(521, 100, 100, 0.5); // ×200 → 1
        s.vy = 1.5;
        let mut rng = UnifiedRandom::new(239);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(239);
        let mut twin = DustPool::new();
        let idx = twin.new_dust_direct(
            &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 228,
            6.0, 1.5, 0, Color::TRANSPARENT, 3.0,
        );
        let d = twin.slot_mut(idx);
        d.no_gravity = true;
        d.velocity *= 5.0;
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 29 — the Queen Slime's live double-Lerp colour
    /// (`NPC.cs:82993-83011`): the INNER NextFloat rides first, A=150,
    /// the ×0.3 velocity + 0.3·vel add, the Next(3)==0 gate.
    #[test]
    fn w4_g62_the_queen_slime_live_shimmer() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(657, 100, 100, 10.0);
        s.vx = 1.0;
        s.vy = -2.0;
        let mut rng = UnifiedRandom::new(241);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(241);
        let mut twin = DustPool::new();
        for _ in 0..12 {
            let inner_t = twin_rng.next_float();
            let outer_t = twin_rng.next_float();
            let inner = lerp_color(Color::new(200, 200, 200, 255), Color::new(255, 80, 255, 255), inner_t);
            let mut tint = lerp_color(Color::new(0, 160, 255, 255), inner, outer_t);
            tint.a = 150;
            let idx = twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 4,
                2.0, -1.0, 50, tint, 1.0,
            );
            let d = twin.slot_mut(idx);
            d.velocity *= 0.3;
            d.velocity += Vec2::new(1.0, -2.0) * 0.3;
            if twin_rng.next_max(3) == 0 {
                d.no_gravity = true;
                d.scale *= 1.2;
            }
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // A dead Queen draws nothing (the 150-burst is g60's).
        let dead = snap(657, 0, 100, 10.0);
        let mut r2 = UnifiedRandom::new(241);
        let t2 = UnifiedRandom::new(241);
        let mut p2 = DustPool::new();
        replay_hit_dust(&dead, &mut r2, &mut p2, &mut gore, &ctx, &world);
        assert_eq!(r2, t2);
    }

    /// W4-g62 batch 29 — the crystal ring (`NPC.cs:84082-84097`): the
    /// two NextDouble spin draws FIRST, then 24 × (spawn, rotated
    /// velocity with one NextFloat, SkyBlue, scale add NextFloat).
    #[test]
    fn w4_g62_the_crystal_ring_mirrors() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(522, -1, 1000, 5.0); // every strike
        let mut rng = UnifiedRandom::new(251);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut t2 = UnifiedRandom::new(251);
        let mut twin = DustPool::new();
        // `NPC.cs:84084` — `RotatedByRandom(3.1415927410125732)` (f32 π).
        let max = 3.1415927410125732;
        assert_eq!(max, std::f32::consts::PI as f64, "the widened float-PI literal");
        let angle = t2.next_double() * max - t2.next_double() * max;
        let spin = crate::bow_launch::rotated_by(Vec2::new(0.0, -3.0), angle);
        for i in 0..24u32 {
            let idx = twin.new_dust(
                &mut t2, &ctx, &world, Vec2::new(112.0, 109.0), 0, 0, 66,
                0.0, 0.0, 0, Color::TRANSPARENT, 1.0,
            );
            let d = twin.slot_mut(idx);
            d.position = Vec2::new(112.0, 109.0);
            let a = (std::f32::consts::PI * 2.0 * i as f32 / 24.0) as f64;
            let v = crate::bow_launch::rotated_by(spin, a);
            let f = 0.8 + t2.next_float() * 0.4;
            d.velocity = v * Vec2::new(1.05, 1.0) * f * 2.0;
            d.color = Color::new(135, 206, 235, 255);
            d.no_gravity = true;
            d.scale += 0.5 + t2.next_float();
        }
        assert_eq!(rng, t2);
        assert_eq!(dust.slots(), twin.slots());
    }

    /// W4-g62 batch 30 — the gold-critter block runs BEFORE the chain
    /// (`NPC.cs:85748-85764`): FLAT 10 with the Next(232,234) arg per dust;
    /// 627 falls through to the `:87079-87082` ×20 dust-5 arm AFTER it.
    #[test]
    fn w4_g62_the_gold_critter_block_and_the_627_fallthrough() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(442, 10, 10, 1.0);
        let mut rng = UnifiedRandom::new(257);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(257);
        let mut twin = DustPool::new();
        for _ in 0..10 {
            let t = twin_rng.next_range(232, 234);
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, t,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        // 627: the gold block THEN the ×20 chain arm (dmg/lifeMax·20 = 2).
        let g = snap(627, 100, 100, 10.0);
        let mut r2 = UnifiedRandom::new(257);
        let mut p2 = DustPool::new();
        replay_hit_dust(&g, &mut r2, &mut p2, &mut gore, &ctx, &world);
        let mut t2 = UnifiedRandom::new(257);
        let mut q2 = DustPool::new();
        for _ in 0..10 {
            let t = t2.next_range(232, 234);
            q2.new_dust(
                &mut t2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, t,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        for _ in 0..2 {
            q2.new_dust(
                &mut t2, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        assert_eq!(r2, t2);
        assert_eq!(p2.slots(), q2.slots());
        // The tail rows: 480/185/156/266 ×100 dust 5, 267 ×50.
        for (t, mult) in [(480, 100.0), (185, 100.0), (156, 100.0), (266, 100.0), (267, 50.0)] {
            let s3 = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r3 = UnifiedRandom::new(257);
            let mut p3 = DustPool::new();
            replay_hit_dust(&s3, &mut r3, &mut p3, &mut gore, &ctx, &world);
            assert_eq!(p3.slots().iter().filter(|d| d.active).count() as u32, want, "type {t}");
        }
    }

    /// W4-g62 batch 31 — the DD2 Direct bursts (`NPC.cs:83502-83593`):
    /// the per-type post-write (620 scale 1.7, 619 fadeIn 1.7,
    /// 618 scale 2), velocity ×2.5; 478's FLAT 10; the crawltipede ×50.
    #[test]
    fn w4_g62_the_dd2_direct_bursts_and_the_tail() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        for (t, mult) in [(620, 150.0), (619, 150.0), (618, 200.0)] {
            let s = snap(t, 100, 100, 10.0 / mult * 100.0); // → 10 iterations
            let mut rng = UnifiedRandom::new(263);
            let mut dust = DustPool::new();
            replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
            let mut twin_rng = UnifiedRandom::new(263);
            let mut twin = DustPool::new();
            for _ in 0..10 {
                let idx = twin.new_dust_direct(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                    1.0, -1.0, 0, Color::default(), 1.0,
                );
                let d = twin.slot_mut(idx);
                d.velocity *= 2.5;
                match t {
                    620 => d.scale = 1.7,
                    619 => d.fade_in = 1.7,
                    _ => d.scale = 2.0,
                }
            }
            assert_eq!(rng, twin_rng, "type {t}");
            assert_eq!(dust.slots(), twin.slots(), "type {t}");
        }
        let f = snap(478, 100, 100, 1.0);
        let mut r = UnifiedRandom::new(263);
        let mut p = DustPool::new();
        replay_hit_dust(&f, &mut r, &mut p, &mut gore, &ctx, &world);
        let live: Vec<_> = p.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 10);
        assert!(live.iter().all(|d| d.dust_type == 238 && d.no_gravity));
        for t in [412, 466, 468, 469, 463, 461] {
            let s2 = snap(t, 100, 100, 10.0);
            let mult = if t == 412 { 50.0 } else { 100.0 };
            let want = hit_count(10.0, 100, mult);
            let mut r2 = UnifiedRandom::new(263);
            let mut p2 = DustPool::new();
            replay_hit_dust(&s2, &mut r2, &mut p2, &mut gore, &ctx, &world);
            assert_eq!(p2.slots().iter().filter(|d| d.active).count() as u32, want, "type {t}");
        }
    }

    /// `snap` with the kind's real C# `SetDefaults` box (`NPC.cs:17783-
    /// 17784` 694 44x44, `:15451-15452` 519 26x26, `:15048-15049` 402
    /// 32x32) so the spawn box/centre `width, height, Center` reads
    /// like the production capture (`Npc::size`/`Npc::center`).
    fn snap_real(npc_type: i32, life: i32, life_max: i32, dmg: f64) -> HitDustSnapshot {
        let mut s = snap(npc_type, life, life_max, dmg);
        let (w, h) = match npc_type {
            694 => (44, 44),
            519 => (26, 26),
            402 => (32, 32),
            _ => (s.w, s.h),
        };
        s.w = w;
        s.h = h;
        s.cx = s.x + w as f32 / 2.0;
        s.cy = s.y + h as f32 / 2.0;
        s
    }

    /// W4-g62 batch 32 + 35 — the Deerclops LIVE clamped gore burst
    /// (`NPC.cs:89789-89800`): max(1,min(5,(int)(dmg/lifeMax·3))) × gore
    /// 1008, NO dust; per gore TWO NextFloat argument draws (X then Y),
    /// the int truncation BEFORE the ×0.5, position = Centre + offset,
    /// this.scale carried (the f5 death-twin shape, the :89796 body —
    /// the research/111 hand-off). Draw-for-draw + gore-slot twin.
    /// Also: the Skeletron hands ×100 dust 26; 381's martian divisor.
    #[test]
    fn w4_g62_the_deerclops_clamp_and_the_final_tail() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        // A tiny hit still spawns ONE gore (the max(1,..) clamp).
        let tiny = snap_real(694, 100, 100, 1.0);
        assert_eq!((tiny.w, tiny.h), (44, 44), "694 is 44x44 (NPC.cs:17783-17784)");
        let mut rng = UnifiedRandom::new(269);
        let mut dust = DustPool::new();
        replay_hit_dust(&tiny, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin = UnifiedRandom::new(269);
        let mut twin_gore = GorePool::new();
        // The twin anchor: (-44 + (int)(44·NextFloat))·0.5 etc., the
        // kind's real 44x44 box, Centre (122, 122), scale 1.0.
        let ox = (-tiny.w + (tiny.w as f32 * twin.next_float()) as i32) as f32 * 0.5;
        let oy = (-tiny.h + (tiny.h as f32 * twin.next_float()) as i32) as f32 * 0.5;
        twin_gore.new_gore(&mut twin, &world, Vec2::new(tiny.cx + ox, tiny.cy + oy), Vec2::ZERO, 1008, 1.0);
        assert_eq!(rng, twin);
        assert_eq!(gore.slots(), twin_gore.slots());
        assert!(dust.slots().iter().all(|d| !d.active), "no live dust");
        // An overkill clamps at 5 gores = 10 argument floats + 5 spawns.
        let big = snap_real(694, 100, 100, 9999.0);
        let mut r2 = UnifiedRandom::new(269);
        let mut p2 = DustPool::new();
        let mut g2 = GorePool::new();
        replay_hit_dust(&big, &mut r2, &mut p2, &mut g2, &ctx, &world);
        let mut t2 = UnifiedRandom::new(269);
        let mut q2 = GorePool::new();
        for _ in 0..5 {
            let ox = (-big.w + (big.w as f32 * t2.next_float()) as i32) as f32 * 0.5;
            let oy = (-big.h + (big.h as f32 * t2.next_float()) as i32) as f32 * 0.5;
            q2.new_gore(&mut t2, &world, Vec2::new(big.cx + ox, big.cy + oy), Vec2::ZERO, 1008, 1.0);
        }
        assert_eq!(r2, t2);
        assert_eq!(g2.slots(), q2.slots());
        assert_eq!(g2.slots().iter().filter(|g| g.active).count(), 5);
        // The hands: ×100 dust 26; the EoW segments ×50 dust 5.
        for (t, dt, mult) in [(35, 26, 100.0), (36, 26, 100.0), (68, 26, 100.0), (95, 5, 50.0), (462, 5, 100.0)] {
            let s = snap(t, 100, 100, 10.0);
            let want = hit_count(10.0, 100, mult);
            let mut r3 = UnifiedRandom::new(269);
            let mut p3 = DustPool::new();
            replay_hit_dust(&s, &mut r3, &mut p3, &mut gore, &ctx, &world);
            let live: Vec<_> = p3.slots().iter().filter(|d| d.active).collect();
            assert_eq!(live.len() as u32, want, "type {t}");
            assert!(live.iter().all(|d| d.dust_type == dt), "type {t}");
        }
        let m = snap(381, 300, 300, 15000.0); // divisor → 1
        let mut r4 = UnifiedRandom::new(269);
        let mut p4 = DustPool::new();
        replay_hit_dust(&m, &mut r4, &mut p4, &mut gore, &ctx, &world);
        assert_eq!(p4.slots().iter().filter(|d| d.active).count(), 1);
        assert!(p4.slots().iter().filter(|d| d.active).all(|d| d.dust_type == 227));
    }

    /// W4-g62 batch 33 — the SolarGoop's trail walk (`NPC.cs:84063-
    /// 84080`): EVERY strike (even a killing blow — no life gate), the
    /// stride-3 walk over the RESIZED 20-slot ring (`NPCID.cs:4809`
    /// 519→20): slots 0/3/6/9/12/15/18 — FLAT 7 groups × 5 = 35 spawns
    /// (the TRAILCACHE WIDENING; the 10-ring stand-in walked only 4
    /// groups). (int)-truncated positions, NO zero-break (an all-zero
    /// fresh ring spawns its 7×5 dusts AT (0,0), the C#'s fresh-NPC
    /// shape). Per dust: the SelectRandom Next(3) arg FIRST, then the
    /// pool internals, then alpha 200 / ×2.4 / scale += NextFloat.
    /// Draw-for-draw twin.
    #[test]
    fn w4_g62_the_goop_trail_walks_every_third_slot_without_a_break() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        // A filled 20-ring with fractional visited slots: the (int)
        // cast truncates. life < 0 — a KILLING blow still fires.
        let mut s = snap_real(519, -1, 1, 9999.0); // the goop's lifeMax 1
        assert_eq!((s.w, s.h), (26, 26), "519 is 26x26 (NPC.cs:15451-15452)");
        assert_eq!(s.trail_len, 20, "the 519 TrailCacheLength row");
        // The visited slots 0,3,6,9,12,15,18 carry positions; the rest
        // are non-visited filler (the walk never reads them).
        let visited = [
            Vec2::new(100.9, 200.9), // slot 0
            Vec2::new(88.5, 190.25), // slot 3
            Vec2::new(76.0, 180.0),  // slot 6
            Vec2::new(64.0, 170.0),  // slot 9
            Vec2::new(52.5, 160.5),  // slot 12
            Vec2::new(40.25, 150.75),// slot 15
            Vec2::new(28.9, 140.1),  // slot 18
        ];
        for (g, &p) in visited.iter().enumerate() {
            s.old_pos[g * 3] = p;
        }
        let mut rng = UnifiedRandom::new(271);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(271);
        let mut twin = DustPool::new();
        for slot in [
            Vec2::new(100.0, 200.0), // (int)100.9 / (int)200.9
            Vec2::new(88.0, 190.0),
            Vec2::new(76.0, 180.0),
            Vec2::new(64.0, 170.0),
            Vec2::new(52.0, 160.0),
            Vec2::new(40.0, 150.0),
            Vec2::new(28.0, 140.0),
        ] {
            for _ in 0..5 {
                let t = [6, 259, 158][twin_rng.next_max(3) as usize];
                let idx = twin.new_dust(
                    &mut twin_rng, &ctx, &world, slot, s.w, s.h, t,
                    2.5, -2.5, 0, Color::default(), 1.0,
                );
                let d = twin.slot_mut(idx);
                d.alpha = 200;
                d.velocity *= 2.4;
                d.scale += twin_rng.next_float();
            }
        }
        assert_eq!(rng, twin_rng, "the stream matches call-for-call");
        assert_eq!(dust.slots(), twin.slots());
        // The fresh all-zero ring still fires all SEVEN slot groups —
        // at (0,0) (NO zero-break, unlike the 402 arm).
        let z = snap_real(519, 1, 1, 0.0);
        let mut rz = UnifiedRandom::new(271);
        let mut pz = DustPool::new();
        replay_hit_dust(&z, &mut rz, &mut pz, &mut gore, &ctx, &world);
        let mut tz = UnifiedRandom::new(271);
        let mut qz = DustPool::new();
        for _ in 0..7 {
            for _ in 0..5 {
                let t = [6, 259, 158][tz.next_max(3) as usize];
                let idx = qz.new_dust(
                    &mut tz, &ctx, &world, Vec2::ZERO, z.w, z.h, t,
                    2.5, -2.5, 0, Color::default(), 1.0,
                );
                let d = qz.slot_mut(idx);
                d.alpha = 200;
                d.velocity *= 2.4;
                d.scale += tz.next_float();
            }
        }
        assert_eq!(rz, tz);
        assert_eq!(pz.slots(), qz.slots());
    }

    /// W4-g62 batch 34 — the Stardust Worm Head's LIVE arm (`NPC.cs:
    /// 84651-84686`): ×(dmg/lifeMax·3) iterations of (Next(3) head 17 +
    /// Next(2) head 229 + the per-slot Next(4) trail gate). The LIVE
    /// ring: slots 0-2 filled, slot 3 zero — a passing gate on slot 3
    /// BREAKS (slots 4-35 draw nothing THAT iteration; the next
    /// iteration starts its walk over). TRAILCACHE WIDENING: the walk
    /// covers the RESIZED 36 slots (`NPCID.cs:4809` 402→36); the
    /// fresh-ring twin draws up to 36 gates per iteration, not 10.
    /// The twin mirrors every draw.
    #[test]
    fn w4_g62_the_worm_head_live_trail_gates_per_slot() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap_real(402, 700, 700, 700.0); // ×3 → 3 iterations
        assert_eq!((s.w, s.h), (32, 32), "402 is 32x32 (NPC.cs:15048-15049)");
        assert_eq!(s.trail_len, 36, "the 402 TrailCacheLength row");
        s.old_pos[0] = Vec2::new(100.0, 100.0);
        s.old_pos[1] = Vec2::new(94.0, 101.0);
        s.old_pos[2] = Vec2::new(88.0, 103.0);
        // Slots 3..36 stay ZERO — the fresh-tail shape.
        let mut rng = UnifiedRandom::new(277);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(277);
        let mut twin = DustPool::new();
        for _ in 0..3 {
            if twin_rng.next_max(3) == 0 {
                twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), s.w, s.h, 17,
                    1.0, -1.0, 0, Color::TRANSPARENT, 0.75,
                );
            }
            if twin_rng.next_max(2) == 0 {
                let idx = twin.new_dust(
                    &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), s.w, s.h, 229,
                    0.0, 0.0, 0, Color::default(), 1.0,
                );
                twin.slot_mut(idx).no_gravity = true;
            }
            for &slot in &s.old_pos[..s.trail_len] {
                if twin_rng.next_max(4) == 0 {
                    if slot == Vec2::ZERO {
                        break;
                    }
                    if twin_rng.next_max(3) == 0 {
                        twin.new_dust(
                            &mut twin_rng, &ctx, &world, slot, s.w, s.h, 17,
                            1.0, -1.0, 0, Color::TRANSPARENT, 0.75,
                        );
                    }
                    if twin_rng.next_max(2) == 0 {
                        let idx = twin.new_dust(
                            &mut twin_rng, &ctx, &world, slot, s.w, s.h, 229,
                            0.0, 0.0, 0, Color::default(), 1.0,
                        );
                        twin.slot_mut(idx).no_gravity = true;
                    }
                }
            }
        }
        assert_eq!(rng, twin_rng, "the stream matches call-for-call");
        assert_eq!(dust.slots(), twin.slots());
        // The fresh all-zero ring: each iteration's walk draws gates
        // until the FIRST passing one breaks at slot 0 (the C#'s
        // never-updated shape — g60's death witness precedent). Up to
        // 36 gate draws per iteration now (the widened ring).
        let z = snap_real(402, 700, 700, 700.0);
        let mut rz = UnifiedRandom::new(277);
        let mut pz = DustPool::new();
        replay_hit_dust(&z, &mut rz, &mut pz, &mut gore, &ctx, &world);
        let mut tz = UnifiedRandom::new(277);
        let mut qz = DustPool::new();
        for _ in 0..3 {
            if tz.next_max(3) == 0 {
                qz.new_dust(
                    &mut tz, &ctx, &world, Vec2::new(100.0, 100.0), z.w, z.h, 17,
                    1.0, -1.0, 0, Color::TRANSPARENT, 0.75,
                );
            }
            if tz.next_max(2) == 0 {
                let idx = qz.new_dust(
                    &mut tz, &ctx, &world, Vec2::new(100.0, 100.0), z.w, z.h, 229,
                    0.0, 0.0, 0, Color::default(), 1.0,
                );
                qz.slot_mut(idx).no_gravity = true;
            }
            for _ in 0..36 {
                if tz.next_max(4) == 0 {
                    break; // slot 0 is zero
                }
            }
        }
        assert_eq!(rz, tz);
        assert_eq!(pz.slots(), qz.slots());
        // A dead snapshot draws NOTHING (the death half :84687-84723
        // is g60's site — this lane's replay stays silent).
        let d = snap_real(402, 0, 700, 700.0);
        let mut rd = UnifiedRandom::new(277);
        let peek = rd.clone();
        let mut pd = DustPool::new();
        replay_hit_dust(&d, &mut rd, &mut pd, &mut gore, &ctx, &world);
        assert_eq!(rd, peek, "no draws on the death side");
        assert!(pd.slots().iter().all(|x| !x.active));
    }

    /// W4-g62 batch 35 — the 133 WanderingEye eye-pop latch (`NPC.cs:
    /// 87656-87679`, latch 87664-87668; the g60f §12.8.3 hand-off after
    /// the f10-overrun delete): the CAPTURE computes the gate on strike-time state
    /// (`life < lifeMax*0.5f && localAI[0] == 0`, f32 casts); the
    /// replay spawns ONE gore 1 at position/velocity, scale 1f
    /// default, ZERO argument draws (only the pool's own 2 kicks).
    /// A latched eye (localAI[0] == 1) or an at/above-half eye never
    /// fires; a killing blow (life <= 0) never fires (the C# gate sits
    /// INSIDE the `life > 0` half). The localAI write is the STRIKE
    /// ENTRY's (npc.rs — the seam witness pins it).
    #[test]
    fn w4_g62_the_eye_pop_latch_spawns_one_gore_once() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut n = Npc::new(NpcKind::WanderingEye, 100.0, 100.0, 1, 0.0);
        n.max_hp = 100;
        n.hp = 49; // below half, latch still 0
        n.local_ai[0] = 0.0;
        let s = HitDustSnapshot::capture(&n, 1, 1);
        assert!(s.eye_pop_latched, "49 < 50 with latch 0 fires");
        let mut rng = UnifiedRandom::new(281);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        // Twin: 1 dust 5 (1/100·100 = 1), then the gore — no gate draw.
        let mut twin_rng = UnifiedRandom::new(281);
        let mut twin = DustPool::new();
        let mut twin_gore = GorePool::new();
        twin.new_dust(
            &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), n.size().0 as i32, n.size().1 as i32, 5,
            1.0, -1.0, 0, Color::default(), 1.0,
        );
        twin_gore.new_gore(&mut twin_rng, &world, Vec2::new(100.0, 100.0), Vec2::new(n.vx, n.vy), 1, 1.0);
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        assert_eq!(gore.slots(), twin_gore.slots());
        assert_eq!(gore.slots().iter().filter(|g| g.active).count(), 1);
        // The capture does NOT write the latch (the strike ENTRY does,
        // right after the push — the seam witness pins that order).
        assert_eq!(n.local_ai[0], 0.0);
        // At exactly half: NO latch (the C# `<` is strict).
        n.hp = 50;
        assert!(!HitDustSnapshot::capture(&n, 1, 1).eye_pop_latched);
        // Already latched: NO second pop.
        n.hp = 10;
        n.local_ai[0] = 1.0;
        assert!(!HitDustSnapshot::capture(&n, 1, 1).eye_pop_latched);
        // A killing blow: NO latch (the gate sits under life > 0).
        n.local_ai[0] = 0.0;
        n.hp = 0;
        assert!(!HitDustSnapshot::capture(&n, 1, 1).eye_pop_latched);
        // An unlatched snapshot replays dust-only — zero gore draws.
        let mut plain = snap(133, 20, 100, 10.0);
        plain.eye_pop_latched = false;
        let mut r2 = UnifiedRandom::new(281);
        let mut p2 = DustPool::new();
        let mut g2 = GorePool::new();
        replay_hit_dust(&plain, &mut r2, &mut p2, &mut g2, &ctx, &world);
        assert!(g2.slots().iter().all(|g| !g.active), "no body without the latch");
    }

    /// W4-g62 batch 35 — the 632 MaggotZombie gated body (`NPC.cs:
    /// 88072-88102`, gate 88084-88087): the Next(5) draws ALWAYS after
    /// the ×100 dust-5 loop; on ==0 ONE gore 1217 at position/velocity, scale 1f
    /// default. A seed whose gate fails spawns nothing (the gate draw
    /// still rides). Twin mirrors gate + conditional body.
    #[test]
    fn w4_g62_the_maggot_zombie_gore_gate_spawns_1217() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(632, 40, 40, 4.0); // ×100 → 10 dusts
        let mut rng = UnifiedRandom::new(3);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        let mut twin_rng = UnifiedRandom::new(3);
        let mut twin = DustPool::new();
        let mut twin_gore = GorePool::new();
        for _ in 0..10 {
            twin.new_dust(
                &mut twin_rng, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                1.0, -1.0, 0, Color::default(), 1.0,
            );
        }
        if twin_rng.next_max(5) == 0 {
            twin_gore.new_gore(&mut twin_rng, &world, Vec2::new(100.0, 100.0), Vec2::ZERO, 1217, 1.0);
        }
        assert_eq!(rng, twin_rng);
        assert_eq!(dust.slots(), twin.slots());
        assert_eq!(gore.slots(), twin_gore.slots());
        // Sweep seeds until BOTH gate outcomes are witnessed (the
        // deterministic stream guarantees both within a short walk).
        let mut saw_pass = false;
        let mut saw_fail = false;
        for seed in 0..64u64 {
            let mut r = UnifiedRandom::new(seed as i32);
            let mut p = DustPool::new();
            let mut g = GorePool::new();
            replay_hit_dust(&s, &mut r, &mut p, &mut g, &ctx, &world);
            let live = g.slots().iter().filter(|x| x.active).count();
            let mut probe = UnifiedRandom::new(seed as i32);
            let mut probe_pool = DustPool::new();
            for _ in 0..10 {
                probe_pool.new_dust(
                    &mut probe, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 5,
                    1.0, -1.0, 0, Color::default(), 1.0,
                );
            }
            if probe.next_max(5) == 0 {
                assert_eq!(live, 1, "seed {seed}: the passing gate spawns 1217");
                assert!(g.slots().iter().filter(|x| x.active).all(|x| x.gore_type == 1217));
                saw_pass = true;
            } else {
                assert_eq!(live, 0, "seed {seed}: the failing gate spawns nothing");
                saw_fail = true;
            }
        }
        assert!(saw_pass && saw_fail, "both gate outcomes witnessed");
    }

    /// A10-0021 / `NPC.cs:83724-83736` — the TargetDummy (488) HitEffect
    /// recoil latch: every strike writes `localAI[0] = clamp((int)dmg, 20,
    /// 120)` and `localAI[1] = hitDirection` at the strike entry
    /// (`Npc::capture_hit_dust`), so FindFrame case 488 (`:71762-71793`)
    /// sees a nonzero recoil clock. RNG-free: the replay draws nothing.
    #[test]
    fn a10_0021_target_dummy_hit_latch_writes_local_ai() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut n = Npc::new(NpcKind::TargetDummy, 100.0, 100.0, 1, 0.0);
        assert_eq!(n.local_ai[0], 0.0);
        assert_eq!(n.local_ai[1], 0.0);
        // Below the floor: 5 -> 20; hitDirection carried verbatim.
        n.capture_hit_dust(5, -1);
        assert_eq!(n.local_ai[0], 20.0);
        assert_eq!(n.local_ai[1], -1.0);
        assert_eq!(n.wants_hit_dust.len(), 1);
        assert_eq!(n.wants_hit_dust[0].npc_type, 488);
        // Inside the band: kept as (int)dmg.
        n.capture_hit_dust(77, 1);
        assert_eq!(n.local_ai[0], 77.0);
        assert_eq!(n.local_ai[1], 1.0);
        // Above the ceiling: 500 -> 120; a zero direction stays 0.
        n.capture_hit_dust(500, 0);
        assert_eq!(n.local_ai[0], 120.0);
        assert_eq!(n.local_ai[1], 0.0);
        // The replay of the 488 snapshot is draw-free (the arm is the
        // latch only): RNG untouched, no dust/gore spawned.
        let s = n.wants_hit_dust[2];
        let mut rng = UnifiedRandom::new(41);
        let peek = rng.clone();
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);
        assert_eq!(rng, peek);
        assert!(dust.slots().iter().all(|d| !d.active));
        assert!(gore.slots().iter().all(|g| !g.active));
        // Other kinds keep localAI untouched by the strike entry.
        let mut slime = Npc::new(NpcKind::Slime, 100.0, 100.0, 1, 0.0);
        slime.capture_hit_dust(50, 1);
        assert_eq!(slime.local_ai[0], 0.0);
        assert_eq!(slime.local_ai[1], 0.0);
    }

    /// C0333 — `NPC.cs:82849-82874`: a DEAD Prismatic Lacewing (661) runs the
    /// 100-iteration death ring (Next(5)==0 gate, hsl tint ×0.5, dust 267 at
    /// Centre + NextVector2Circular(w,h), velocity ×0.6, fadeIn 0.7+NextFloat·1.1,
    /// scale 0.35, CloneDust sibling) instead of emitting nothing at the
    /// `life <= 0` early-return.
    #[test]
    fn a5_c0333_dead_661_lacewing_emits_the_death_burst() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let s = snap(661, 0, 100, 10.0);
        let mut rng = UnifiedRandom::new(661);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);

        let mut tr = UnifiedRandom::new(661);
        let mut td = DustPool::new();
        for i in 0..100u32 {
            if tr.next_max(5) == 0 {
                let hsl = tr_core::tile_light::hsl_to_rgb(i as f32 / 100.0 % 1.0, 1.0, 0.5);
                let tint = Color::new(
                    (hsl[0] * 255.0 * 0.5) as u8,
                    (hsl[1] * 255.0 * 0.5) as u8,
                    (hsl[2] * 255.0 * 0.5) as u8,
                    (255.0 * 0.5) as u8,
                );
                let idx = td.new_dust(
                    &mut tr, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 267,
                    0.0, 0.0, 0, tint, 1.0,
                );
                let angle = (std::f32::consts::TAU * tr.next_float()) as f64;
                let unit = Vec2::new(angle.cos() as f32, angle.sin() as f32);
                let circ = unit * Vec2::new(24.0, 18.0) * tr.next_float();
                let d = td.slot_mut(idx);
                d.position = Vec2::new(112.0 + circ.x, 109.0 + circ.y);
                d.velocity = (d.position - Vec2::new(112.0, 109.0)) * 0.6;
                d.no_gravity = true;
                d.fade_in = 0.7 + tr.next_float() * 1.1;
                d.scale = 0.35;
                let sib = td.clone_dust(&mut tr, &ctx, &world, idx);
                let sd = td.slot_mut(sib);
                sd.scale /= 2.0;
                sd.fade_in *= 0.85;
                sd.color = Color::new(127, 127, 127, 127);
            }
        }
        assert_eq!(rng, tr);
        assert_eq!(dust.slots(), td.slots());
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert!(!live.is_empty(), "the death ring emitted dusts");
        assert!(live.iter().all(|d| d.dust_type == 267));
    }

    /// C0334 — `NPC.cs:82888-82897`: a DEAD Ancient Cultist Squidhead (521)
    /// runs the fixed 200× dust-228 NewDustDirect burst at (6·dir, vy),
    /// Transparent, scale 3, noGravity + velocity ×5.
    #[test]
    fn a5_c0334_dead_521_squidhead_emits_200_dust_228() {
        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut s = snap(521, 0, 100, 0.5);
        s.vy = 1.5;
        let mut rng = UnifiedRandom::new(239);
        let mut dust = DustPool::new();
        replay_hit_dust(&s, &mut rng, &mut dust, &mut gore, &ctx, &world);

        let mut tr = UnifiedRandom::new(239);
        let mut td = DustPool::new();
        for _ in 0..200 {
            let idx = td.new_dust_direct(
                &mut tr, &ctx, &world, Vec2::new(100.0, 100.0), 24, 18, 228,
                6.0, 1.5, 0, Color::TRANSPARENT, 3.0,
            );
            let d = td.slot_mut(idx);
            d.no_gravity = true;
            d.velocity *= 5.0;
        }
        assert_eq!(rng, tr);
        assert_eq!(dust.slots(), td.slots());
        let live: Vec<_> = dust.slots().iter().filter(|d| d.active).collect();
        assert_eq!(live.len(), 200);
        assert!(live.iter().all(|d| d.dust_type == 228 && d.no_gravity));
    }

    /// C0335 — `NPC.cs:82358-82363` + `:82480`: on the list-less strike paths
    /// (`hurt_inner`/`hurt_from_projectile`) the carrier's post-strike life is
    /// parked in `pending_pool_damage`, so the snapshot must read
    /// `hp - pending_pool_damage` as `life`; a lethal parked hit therefore
    /// suppresses the LIVE arm (empty replay) while a non-carrier keeps `hp`.
    #[test]
    fn a5_c0335_carrier_segment_snapshot_uses_pool_life() {
        let mut seg = Npc::new(NpcKind::DevourerBody, 100.0, 100.0, 1, 0.0);
        seg.worm_id = 77;
        seg.seg_index = 1;
        seg.hp = 50;
        seg.max_hp = 100;
        assert!(seg.has_carrier(), "the body segment resolves its pool");
        // Non-lethal parked strike: 50 - 30 = 20 (C# carrier life after the hit).
        seg.pending_pool_damage = 30;
        let live_snap = HitDustSnapshot::capture(&seg, 30, 1);
        assert_eq!(live_snap.life, 20, "post-strike pool life is hp - pending");
        assert_eq!(live_snap.life_max, 100);
        // Lethal parked strike: 50 - 50 = 0 -> the live arm is suppressed.
        seg.pending_pool_damage = 50;
        let dead_snap = HitDustSnapshot::capture(&seg, 50, 1);
        assert_eq!(dead_snap.life, 0, "lethal strike leaves no positive life");

        let world = air();
        let ctx = ctx();
        let mut gore = GorePool::new();
        let mut rng = UnifiedRandom::new(71);
        let peek = rng.clone();
        let mut dust = DustPool::new();
        replay_hit_dust(&dead_snap, &mut rng, &mut dust, &mut gore, &ctx, &world);
        assert_eq!(rng, peek, "dead carrier segment draws nothing live");
        assert!(dust.slots().iter().all(|d| !d.active));

        let mut r2 = UnifiedRandom::new(71);
        let mut d2 = DustPool::new();
        replay_hit_dust(&live_snap, &mut r2, &mut d2, &mut gore, &ctx, &world);
        assert!(d2.slots().iter().any(|d| d.active), "live carrier segment still bursts");

        // A plain (non-carrier) NPC keeps its own hp even if a stale pending
        // value sits on the struct.
        let mut slime = Npc::new(NpcKind::Slime, 100.0, 100.0, 1, 0.0);
        slime.hp = 40;
        slime.max_hp = 100;
        slime.pending_pool_damage = 15;
        assert!(!slime.has_carrier());
        let snap_plain = HitDustSnapshot::capture(&slime, 5, 1);
        assert_eq!(snap_plain.life, 40);
        assert_eq!(snap_plain.life_max, 100);
    }
}
