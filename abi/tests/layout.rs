//! The records against core's table of the kit's layout.
use btm_abi::*;

#[path = "../../core/src/play/layout_gen.rs"]
mod layout;

macro_rules! same_layout {
    ($record:ident { $($fields:tt)* }) => { same_layout!($record as $record { $($fields)* }) };
    ($record:ident as $layout:ident { $($field:ident = $name:ident),* $(,)? }) => {
        assert_eq!($record::SIZE, layout::$layout::SIZE);
        // SAFETY: the handle's address is only read, never followed.
        let record = unsafe { $record::at(0) };
        $(assert_eq!(record.$field().addr(), layout::$layout::$name, stringify!($name));)*
    };
}

#[test]
fn the_records_match_the_kits_layout() {
    assert_eq!(Game::SIZE, layout::Game::SIZE);
    // SAFETY: as in `same_layout`.
    let game = unsafe { Game::at(0) };
    for (i, player) in (0..).zip(PlayerId::all()) {
        assert_eq!(game.player(player).addr(), layout::Game::players + layout::Player::SIZE * i);
    }
    assert!(PlayerId::all().all(|player| game.player_id(game.player(player)) == Some(player)));
    assert!(game.player_id(game.no_player()).is_none());
    assert_eq!(game.no_player().addr(), layout::Game::players_1b63 + layout::Player::SIZE * 10);
    assert_eq!(game.side(4).map(SideDef::addr), Some(layout::Game::sideDefs + layout::SideDef::SIZE * 4));
    assert!(game.side(5).is_none());
    same_layout!(Game {
        width = width,
        height = height,
        wind_speed_min = windSpeedMin,
        wind_speed_max = windSpeedMax,
        sea_level = seaLevel,
        pool_count = poolCount,
        units = units,
        wind_counter = windCounter,
        wind_speed_denominator = windSpeedDenominator,
        wind_x = windX,
        wind_z = windZ,
        wind_direction = windDirection,
        wind_speed = windSpeed,
        wind_strength = windStrength,
        wind_enabled = windEnabled,
        ui_option_flags = uiOptionFlags,
        ticks = ticks,
        net = net,
        player_count = numPlayers,
        local_player = localPlayer,
        viewed_player = playerIndex,
        base_x = baseX,
        base_y = baseY,
        map_flags = mapFlags,
        units_end = unitsEnd,
        unit_defs = defs,
        commander_death = commanderDeath,
        conditions = list_391ed,
        end_flags = endGameFlags,
        end_victory = endGameVictory,
        map_width = mapWidth,
        map_height = mapHeight,
        feature_count = featureCount,
        features = features,
        visibility_mask = visibilityMask,
        cells = cells,
        buckets = cells_1429f,
        bucket_columns = width_142a3,
        bucket_rows = height_142a7,
        bucket_count = pad_142ab,
        bucket_width_fixed = field_142af,
        bucket_height_fixed = field_142b3,
        overflow_bucket = overflowBucket,
        load_progress = progress_38d73,
        gravity = gravity,
        scan_index = scanIndex,
        pathfinder = pathfinder,
    });
    same_layout!(SimGlobals { economy_packet_tick = g_economyPacketTick });
    // SAFETY: as in `same_layout`.
    let rank_compaction = unsafe { SimGlobals::at(0) }.rank_compaction().addr();
    assert_eq!(rank_compaction, layout::SimGlobals::g_quirks + layout::Quirks::rankCompactionPerTick);
    same_layout!(SideDef { commander = commander });
    same_layout!(PlayerInfo {
        kind = kind,
        side = side,
        flags_97 = flags_97,
        flags_9b = flags_9b,
        flags_9d = flags_9d,
        energy = energy,
        metal = metal,
    });
    same_layout!(SimGlobals {
        meteor_next_strike_time = g_meteorNextStrikeTime,
        meteor_weapon_name = g_meteorWeaponName,
        meteor_spawn_magnitude = g_meteorSpawnMagnitude,
        meteor_spawn_interval = g_meteorSpawnInterval,
        meteor_active = g_meteorActive,
        meteor_strike_end_time = g_meteorStrikeEndTime,
        meteor_origin_x = g_meteorOrigin,
        meteor_shower_duration = g_meteorShowerDuration,
        meteor_weapon = g_meteorWeapon,
        meteors_enabled = g_meteorsEnabled,
        meteor_next_hit_time = g_meteorNextHitTime,
        meteor_target_x = g_meteorTarget,
        meteor_schedule_gap = g_meteorScheduleGap,
    });
    same_layout!(Player {
        active = active,
        reject_reason = rejectReason,
        info = info,
        units_begin = unitsBegin,
        units_end = unitsEnd,
        controller = type_,
        explored = explored,
        explored_width = exploredWidth,
        explored_height = exploredHeight,
        explored_size = exploredSize,
        display_timer = displayTimer,
        kills = kills,
        losses = losses,
        unused_100 = unused_100,
        unused_102 = unused_102,
        commander_kills = commanderKills,
        commander_losses = commanderLosses,
        allied = allied,
        allied_by = alliedBy,
        units_created = unitsCreated,
        unit_count = unitCount,
        rank = rank,
        flags = flags,
        energy = energy,
        energy_income = energyIncome,
        energy_usage = energyUsage,
        metal = metal,
        metal_income = metalIncome,
        metal_usage = metalUsage,
        energy_capacity = energyCapacity,
        metal_capacity = metalCapacity,
        total_energy_produced = totalEnergyProduced,
        total_metal_produced = totalMetalProduced,
        total_energy_consumed = totalEnergyConsumed,
        total_metal_consumed = totalMetalConsumed,
        energy_wasted = energyWasted,
        metal_wasted = metalWasted,
        energy_storage_bonus = energyStorageBonus,
        metal_storage_bonus = metalStorageBonus,
        share_metal = shareMetal,
        share_energy = shareEnergy,
        econ = econ,
        index = index,
    });
    same_layout!(UnitResources { ledgers = energyMake, player = player });
    same_layout!(Unit {
        motion = motion,
        extraction = extraction,
        list = list,
        angles = angles,
        heading = heading,
        pitch = pitch,
        pos = pos,
        cell = cell,
        carrier = carrier,
        footprint = footprint,
        bucket = spatialBucket,
        cargo = cargo,
        cargo_next = cargoNext,
        def = def,
        player = player,
        script = script,
        state = state,
        def_index = unitDefIndex,
        id = id,
        kill_count = killCount,
        net_dirty_flags = netDirtyFlags,
        post_transfer_holdoff = postTransferHoldoff,
        transport_piece = transportPiece,
        player_index = playerIndex,
        build_left = buildLeft,
        health = health,
        activate_flags = activateFlags,
        cob_state_flags = cobStateFlags,
        flags = flags,
    });
    same_layout!(UnitMotion {
        obj = obj,
        movement_class = movementClass,
        velocity = velocity,
        p2 = p2,
        speed = speed,
        turn = turn,
        path_lock_stamp = pathLockStamp,
        last_move_tick = lastMoveTick,
        flags = flags,
    });
    same_layout!(UnitDef {
        ai_weight = aiWeight,
        unit_name = unitname,
        footprint = footprintx,
        yardmap = yardmap,
        script_data = data,
        max_health = maxHealth,
        max_water_depth = maxwaterdepth,
        min_water_depth = minwaterdepth,
        range = range,
        max_slope = maxslope,
        max_water_slope = maxwaterslope,
        draft = draft,
        mobile = mobile,
        max_velocity = maxvelocity,
        brake_rate = brakerate,
        acceleration = acceleration,
        bank_scale = bankscale,
        pitch_scale = pitchscale,
        move_rate_1 = moverate1,
        move_rate_2 = moverate2,
        movement_class = movementclass,
        turn_rate = turnrateUnsigned,
        altitude = altitude,
        weapon_categories = weaponCategories,
        categories = categories,
        flags1 = flags1,
    });
    same_layout!(UnitTypeSet { bits = bits });
    same_layout!(WeaponDef { speed = speed, damage = damage, fire_starter = fireStarter, range = range, flags = flags });
    same_layout!(Cell {
        unit = unit,
        unit2 = unit2,
        height = height,
        high = high,
        low = low,
        metal = metal,
        feature = feature,
        offset_y = offsetY,
        offset_x = offsetX,
        flags = flags,
    });
    same_layout!(Feature { energy = energy, metal = metal, flags = flags16 });
    same_layout!(PassMap {
        footprint = footprintX,
        max_water_depth = maxWaterDepth,
        min_water_depth = minWaterDepth,
        max_slope = maxSlope,
        bad_slope = badSlope,
        max_water_slope = maxWaterSlope,
        bad_water_slope = badWaterSlope,
        defined = defined,
        width = width,
        height = height,
        words = cells,
        last_tick = lastTick,
    });
    same_layout!(SimGlobals { last_place_height = g_lastPlaceHeight, last_place_metal_sum = g_lastPlaceMetalSum });
    // SAFETY: as in `same_layout`.
    let (sim, bucket) = unsafe { (SimGlobals::at(0), Bucket::at(0)) };
    assert_eq!(sim.skip_empty_yardmap().addr(), layout::SimGlobals::g_quirks + layout::Quirks::skipEmptyYardmap);
    assert!(sim.pass_maps().all(|(class, map)| map.addr() == layout::SimGlobals::g_passMaps + layout::PassMap::SIZE * class));
    assert_eq!(sim.pass_maps().count(), 32);
    // The kit has two records of the bytes of a bucket.
    assert_eq!([Bucket::SIZE, layout::Rec::SIZE], [layout::SpatialBucket::SIZE; 2]);
    assert_eq!(bucket.highest().addr(), layout::Rec::a);
    assert_eq!(bucket.highest_near().addr(), layout::Rec::b);
    assert_eq!(bucket.flags().addr(), layout::Rec::flags);
    assert_eq!(bucket.head().addr(), layout::SpatialBucket::head);
    assert_eq!(WeaponSlot::SIZE, layout::UnitWeaponSlot::SIZE);
    // SAFETY: as in `same_layout`.
    let (unit, weapon) = unsafe { (Unit::at(0), WeaponDef::at(layout::Game::weapons + 3 * WeaponDef::SIZE)) };
    assert_eq!(unit.weapon(2).addr(), layout::Unit::weapons + 2 * WeaponSlot::SIZE);
    assert_eq!(game.weapon_id(weapon), Some(3));
    assert_eq!(game.weapon(3).addr(), weapon.addr());
    same_layout!(Order { unit = unit, flags_42 = flags_42 });
    same_layout!(Mission {
        game_type = type_,
        mission_index = missionIndex,
        figures = surfaceMetal,
        units = units,
        unit_count = unitCount,
        rules = rules,
        rule_count = ruleCount,
        features = features,
        feature_count = featureCount,
    });
    same_layout!(MissionRule { kind = type_, id = id, x = x, z = z });
    same_layout!(MissionUnit { texts = name, placement = x });
    same_layout!(MissionFeature { x = x, y = y });
    // SAFETY: as in `same_layout`.
    let (sim, mission, feature) = unsafe { (SimGlobals::at(0), Mission::at(0), MissionFeature::at(0)) };
    assert_eq!(sim.meteor_origin_z().addr(), layout::SimGlobals::g_meteorOrigin + layout::Point16::y);
    assert_eq!(sim.meteor_target_z().addr(), layout::SimGlobals::g_meteorTarget + layout::Point16::y);
    assert_eq!(mission.figures().addr() + 4 * 31, layout::Mission::units);
    assert_eq!(mission.file_name(8).map(Record::addr), Some(layout::Mission::names + 8 * 256));
    assert_eq!(mission.mission_name().addr(), layout::Mission::missionName);
    assert_eq!(feature.name().addr(), layout::MissionFeature::name);
}

#[test]
fn the_features_match_the_kits_layout() {
    same_layout!(Cell {
        unit = unit,
        height = height,
        metal = metal,
        feature = feature,
        spot = spot,
        offset_y = offsetY,
        offset_x = offsetX,
        flags = flags,
    });
    same_layout!(Feature {
        name = name,
        description = description,
        footprint = footprint,
        object = object,
        filename = filename,
        anims = anims,
        sequences = seq,
        anim = anim,
        shadow_anim = shadowAnim,
        burn_weapon = burnweapon,
        burn_time = burnTime,
        damage = damage,
        energy = energy,
        metal = metal,
        dead = dead,
        burnt = burnt,
        reclamate = reclamate,
        height = height,
        spread_chance = spreadChance,
        seed_chance = seedChance,
        seed_spread = seedSpread,
        flags = flags16,
    });
    same_layout!(SpotPool as Pool { spots = entries, feature_unit = featureUnit, heads = usedHead });
    same_layout!(Spot {
        prev = prev,
        next = next,
        state = state,
        anim = anim,
        shadow = shadow,
        pos = pos,
        velocity = vel,
        rotation = rot,
        damage = damage,
        cell = cell,
        feature = feature,
        timer = timer,
        flags = flags,
    });
    same_layout!(FeatureUnit as FeaturePseudoUnit { def = def, def_index = unitDefIndex, flags = flags_110, flags_114 = flags_114 });
    // SAFETY: as in `same_layout`.
    let (game, feature, pool) = unsafe { (Game::at(0), Feature::at(0), SpotPool::at(0)) };
    assert_eq!(game.spot_pool().addr(), layout::Game::pool);
    assert_eq!(feature.sequences().item(7).addr(), layout::Feature::seqreclamateshad);
    assert_eq!([pool.heads().item(1).addr(), pool.heads().item(2).addr()], [layout::Pool::restHead, layout::Pool::freeHead]);
}

#[test]
fn the_load_data_matches_the_kits_layout() {
    same_layout!(Frame as GafFrame {
        width = width,
        height = height,
        x_offset = xOffset,
        y_offset = yOffset,
        layers = layers,
        data = pixelsOrLayers,
    });
    same_layout!(Cursor as Handle { index = index, value = value, kind = kind, sequence = src });
    same_layout!(ModelNode as Object3do {
        vertex_count = vertexCount,
        face_count = faceCount,
        first_face = firstFace,
        box_x = box_x,
        box_z = box_z,
        name = name,
        active = active,
        vertices = vertices,
        faces = faces,
        sibling = sibling,
        child = child,
    });
    same_layout!(Face as PieceFrame { vertex_count = count, unknown_8 = always0, indices = indices, texture = ptr_10 });
    same_layout!(Vertex as Vec3 { x = x, y = y, z = z });
    // SAFETY: as in `same_layout`.
    let sequence = unsafe { Sequence::at(0) };
    assert_eq!(sequence.count().addr(), layout::FrameTable::count);
    assert_eq!(sequence.loops().addr(), layout::GafSequence::kind);
    assert_eq!(sequence.frames().nth(0).addr(), layout::FrameTable::entries);
}

#[test]
fn the_conditions_match_the_kits_layout() {
    same_layout!(MissionConditions {
        victory = victory,
        victory_count = victoryCount,
        defeat = defeat,
        defeat_count = defeatCount,
        active = active,
    });
    same_layout!(MissionCondition { satisfied = satisfied, celebrated = celebrated });
    assert_eq!(DefeatAllUnitsKilled::SIZE, layout::DefeatAllUnitsKilled::SIZE);
    same_layout!(VictoryKillAllMobileUnits { num_units = numUnits });
    same_layout!(VictoryBuildUnitType { name = name, id = id });
    same_layout!(VictoryCaptureUnitType { name = name });
    same_layout!(AllOfTypeKilled as VictoryKillAllOfType { name = name, id = id, count = count });
    same_layout!(AllOfTypeKilled as DefeatAllUnitsKilledOfType { name = name, id = id, count = count });
    same_layout!(UnitTypeKilled as VictoryKillUnitType { name = name, num_left_to_kill = numLeftToKill });
    same_layout!(UnitTypeKilled as DefeatUnitTypeKilled { name = name, num_left_to_kill = numLeftToKill });
    same_layout!(VictoryMoveUnitToRadius { name = name, pos = pos, radius = radius });
    same_layout!(UnitTypePasses as VictoryUnitTypePassesX { name = name, line = x });
    same_layout!(UnitTypePasses as VictoryUnitTypePassesZ { name = name, line = z });
    same_layout!(AnyUnitPasses as DefeatAnyUnitPassesX { line = x });
    same_layout!(AnyUnitPasses as DefeatAnyUnitPassesZ { line = z });
    same_layout!(TimerRunsOut as VictoryTimerRunsOut { end_tick = endTick });
    same_layout!(TimerRunsOut as DefeatDeathTimerRunsOut { end_tick = endTick });
}

#[test]
fn the_records_of_movement_match_the_kits_layout() {
    same_layout!(PathGoal { target = target, owner = owner });
    same_layout!(AiSearchGoal { points = points, count = count, repath_claim_tick = repathClaimTick, flags = flags });
    same_layout!(PatrolGoal { points = points, count = count });
    same_layout!(PackedGoal { pos = pos, vel = vel, heading = heading });
    assert_eq!(PackedGoal::SIZE, layout::PackedPosGoal::SIZE);
    same_layout!(LiteGoal { net_dirty_flags = netDirtyFlags });
    same_layout!(OrderFx { source = source });
    same_layout!(PathOrder {
        flags = flags,
        approach_radius = approachRadius,
        altitude = altitude,
        heading = heading,
        piece = piece,
        unit = unit,
        pos = pos,
        follow_offset = followOffset,
    });
    same_layout!(PathOrderAttach { owner = owner });
    // SAFETY: as in `same_layout`.
    assert_eq!(unsafe { PathOrder::at(0) }.attach().addr(), layout::PathOrder::ref_);
    same_layout!(AirManeuverOrder { flags = flags, target = target, other = other, heading = heading, unit = self_ });
    same_layout!(ApproachRadius { pos = pos, radius = radius, radius_sq = radiusSq });
    same_layout!(RingApproach { pos = pos, inner = inner, outer = outer, inner_sq = innerSq, outer_sq = outerSq });
    same_layout!(PointMarker { x1 = x1, x2 = x2, y1 = y1, y2 = y2 });
}

#[test]
fn the_records_of_los_radar_match_the_kits_layout() {
    same_layout!(Game {
        net_game_flags = netGameFlags,
        projectile_count = projectileCount,
        projectiles = projectiles,
        tidal = tidal,
        eye_count = count_14277,
        eyes = eyes,
        view_dirty_flags = viewDirtyFlags,
        units_per_player = unitsPerPlayer,
        sight_masks = losTable,
        match_flags = matchFlags,
    });
    // SAFETY: as in `same_layout`.
    let (game, sim, def) = unsafe { (Game::at(0), SimGlobals::at(0), UnitDef::at(0)) };
    assert_eq!(game.heights().addr(), layout::Game::grid1 + layout::Grid::cells);
    assert_eq!(game.height_columns().addr(), layout::Game::grid1 + layout::Grid::width);
    assert_eq!(game.height_rows().addr(), layout::Game::grid1 + layout::Grid::height);
    assert_eq!(game.height_count().addr(), layout::Game::grid1 + layout::Grid::count);
    assert_eq!(sim.los_tables().addr(), layout::SimGlobals::g_losTables);
    assert_eq!(def.model_size().item(1).addr(), layout::UnitDef::modelSizeY);
    assert_eq!(def.model_size().item(2).addr(), layout::UnitDef::modelSizeZ);
    same_layout!(SimGlobals { unit_index = g_losUnitIndex });
    same_layout!(Player { share_los = shareLos });
    same_layout!(PlayerInfo { color = color, flags_97_wide = flags_97_wide });
    same_layout!(Unit { work_time = workTime, recently_damaged = recentlyDamagedTimer });
    same_layout!(WeaponSlot as UnitWeaponSlot { stockpile = stockpile });
    same_layout!(UnitDef {
        model_min_x = modelMinX,
        model_min_z = modelMinZ,
        model_max_y = modelMaxY,
        model_size = modelSizeX,
        radar_distance = radardistance,
        sonar_distance = sonardistance,
        min_cloak_distance = mincloakdistance,
        radar_jam_distance = radardistancejam,
        sonar_jam_distance = sonardistancejam,
        flags2 = flags2,
    });
    same_layout!(WeaponDef { coverage = coverage });
    same_layout!(Projectile { weapon = type_, pos = position, attacker = attacker, owner = owner });
    same_layout!(Eye {
        player = player,
        cell_ref = screen,
        sight_distance = x,
        eye_height = flagA,
        frame = flagB,
        frame_ref = flagPtr,
        pos = pos,
        expires = expires,
        cell = screenPos,
    });
    same_layout!(BlockVector { first = firstWord, last = lastWord, end = endWord });
    same_layout!(LosStep { x = a, y = b });
    same_layout!(HeightCell as FogCell { upper = level0, lower = level1 });
    assert_eq!(UnitIndex::SIZE, layout::LosUnitIndex::SIZE);
    same_layout!(UnitIndexEntry as LosUnitIndexEntry { live = live, last_tick = lastTick, has_special = hasSpecial });
    // SAFETY: as in `same_layout`.
    let index = unsafe { UnitIndex::at(0) };
    assert_eq!(PlayerId::new(9).map(|player| index.entry(player).addr()), Some(9 * layout::LosUnitIndexEntry::SIZE));
    // SAFETY: as in `same_layout`.
    let entry = unsafe { UnitIndexEntry::at(0) };
    assert_eq!(entry.visible().addr(), layout::LosUnitIndexEntry::visible);
    assert_eq!(entry.known().addr(), layout::LosUnitIndexEntry::known);
}

#[test]
fn the_records_of_scripts_match_the_kits_layout() {
    // The layout has the unit's script as a `CobScript`, which `UnitScript` extends with one field.
    assert_eq!(UnitScript::SIZE, layout::UnitScript::SIZE);
    // SAFETY: as in `same_layout`.
    let (script, state) = unsafe { (UnitScript::at(0), ModelState::at(0)) };
    assert_eq!(script.scale().addr(), layout::CobScript::scale);
    assert_eq!(script.data().addr(), layout::CobScript::table);
    assert_eq!(script.checksum().addr(), layout::CobScript::checksum);
    assert_eq!(script.statics().addr(), layout::CobScript::statics);
    assert_eq!(script.pieces().addr(), layout::CobScript::pieces);
    assert_eq!(script.changed().addr(), layout::CobScript::changed);
    assert_eq!(script.active_count().addr(), layout::CobScript::activeCount);
    assert_eq!(script.state().addr(), layout::UnitScript::state);
    assert_eq!(script.channel(7).addr(), layout::CobScript::channels + 7 * Channel::SIZE);
    assert_eq!(UnitScript::CHANNELS * Channel::SIZE, layout::CobScript::channels_SZ);
    assert_eq!(state.piece(3).addr(), layout::ModelState::pieces + 3 * ModelPiece::SIZE);
    assert_eq!(ModelState::size_of(3), state.piece(3).addr());
    same_layout!(Channel {
        state = state,
        pc = pc,
        sp = sp,
        delay = delay,
        piece = piece,
        axis = axis,
        waiting = waiting,
        signal = signal,
        callback = callback,
        stack = stack,
    });
    same_layout!(PieceMotion as Piece {
        active = active,
        move_to = move_,
        move_speed = moveSpeed,
        turn_to = turn,
        turn_speed = turnSpeed,
        spin = spin,
        acceleration = acceleration,
    });
    same_layout!(ModelState {
        count = count,
        cache_draw_count = cacheDrawCount,
        anim_dirty = animDirty,
        owner = owner,
        bitmap = bitmap,
        angles = pos,
        root = root,
    });
    same_layout!(ModelPiece {
        whole = object,
        node = object,
        translation = rot_x,
        rotation = short_10,
        offset = offset,
        points = points,
        modified = modified,
        flags = flags,
        sibling = sibling,
        child = child,
        parent = parent,
    });
    same_layout!(ModelNode as Object3do {
        vertex_count = vertexCount,
        origin = box_x,
        name = name,
        vertices = vertices,
        sibling = sibling,
        child = child,
    });
    same_layout!(Vertex as Vec3 { x = x, y = y, z = z });
}

#[test]
fn the_records_of_engine_match_the_kits_layout() {
    same_layout!(Game { net_game_flags = netGameFlags, tidal = tidal, units_per_player = unitsPerPlayer, difficulty = difficulty });
    same_layout!(SimGlobals { random_seed = g_randomSeed });
    same_layout!(Unit { script = script, work_time = workTime });
    same_layout!(UnitDef { economy = energymake, makes_metal = makesMetal });
    same_layout!(MovementClass { name = name, footprint = footprintX });
    same_layout!(SimEventQueue { head = head, tail = tail, dropped = dropped });
    same_layout!(SimEvent { kind = kind, flags = flags, tick = tick, args = args });
    // SAFETY: as in `same_layout`.
    let (sim, queue, def) = unsafe { (SimGlobals::at(0), SimEventQueue::at(0), UnitDef::at(0)) };
    assert_eq!(sim.movement_classes().nth(3).addr(), layout::SimGlobals::g_movementClasses + 3 * layout::MovementClass::SIZE);
    assert_eq!(queue.records().nth(2).addr(), layout::SimEventQueue::records + 2 * layout::SimEvent::SIZE);
    assert_eq!(def.economy().item(9).addr(), layout::UnitDef::metalstorage);
}

#[test]
fn a_player_id_is_0_to_9() {
    assert_eq!([-1, 0, 9, 10, 256].map(|p| PlayerId::new(p).map(PlayerId::get)), [None, Some(0), Some(9), None, None]);
    assert!(PlayerId::all().map(PlayerId::get).eq(0..10));
}

#[test]
fn an_item_is_at_its_place_in_the_array() {
    // SAFETY: as in `same_layout`.
    let pos = unsafe { Unit::at(0) }.pos();
    assert_eq!([0, 2].map(|i| pos.item(i).addr() - pos.addr()), [0, 8]);
}

#[test]
fn the_records_of_weapons_match_the_kits_layout() {
    same_layout!(Game {
        followed_unit = value_142f3,
        tracked = tracked,
        tracked_pos = trackedPos,
        tracked_hold_time = value_1434b,
        water_splash = src1,
        lava_splash = src2,
        piece_explosions = sources,
        debris_count = count_1491b,
        flashes = lists,
        wind = wind,
        shade = shade,
    });
    same_layout!(SimGlobals { exploded_pieces = g_explodedPieces, debris_cache = g_debrisMemCache });
    same_layout!(WeaponSlot as UnitWeaponSlot {
        aim_callback = aimCob,
        weapon = weapon,
        muzzle_delta_z = muzzleAimFromDeltaZ,
        reload = reloadTimer,
        fire_heading = fireHeading,
        fire_pitch = firePitch,
        flags = flags,
    });
    same_layout!(UnitDef {
        model_min = modelMinX,
        model_max = modelMaxX,
        model_max_y_high = modelMaxYHigh,
        damage_modifier = damagemodifier,
        weapons = weapons,
        max_health = maxHealth,
        explode_as = explodeas,
        self_destruct_as = selfdestructas,
    });
    same_layout!(WeaponDef {
        name = name,
        description = description,
        fire = fire,
        table = table,
        start_speed = startSpeed,
        acceleration = acceleration,
        explosion = explosionSeq,
        splash = splash,
        energy_per_shot = energyPerShot,
        metal_per_shot = metalPerShot,
        pitch = pitch,
        shake_magnitude = shakeMagnitude,
        shake_duration = shakeDuration,
        area_of_effect = areaOfEffect,
        edge_damage = edgeDamage,
        reload_time = reloadTime,
        lifetime = lifetime,
        turn_rate = turnRate,
        burst = burst,
        burst_rate = burstRate,
        spread = spread,
        duration = duration,
        life_rand = lifeRand,
        sound = sound,
        sound_hit = soundHit,
        sound_water = soundWater,
        smoke_rate = smokeRate,
        flight_time = flightTime,
        hold_time = holdTime,
        accuracy = accuracy,
        tolerance = tolerance,
        pitch_tolerance = pitchTolerance,
        index = index,
        shot_kind = shotKind,
        colors = colour,
    });
    same_layout!(DamageEntry as DamageTableEntry { name = name, value = value });
    same_layout!(Projectile {
        start = start,
        direction = direction,
        target = target,
        bank = angles,
        speed = speed,
        range = range,
        spawn_tick = spawnTick,
        time = time,
        next_smoke_tick = nextSmokeTick,
        target_unit = targetUnit,
        intercepted = interceptedProjectile,
        cell = cellX,
        ground_height = radius,
        active = active,
        piece = piece,
        propeller_spin = propellerSpin,
        compact_index = compactIndex,
        flags = flags,
    });
    same_layout!(Debris {
        piece = obj,
        anim = ref1,
        second_anim = ref2,
        pos = pos,
        drift = size,
        velocity = vel,
        spin = spin,
        angles = angle_x,
        flags = flags,
    });
    same_layout!(DebrisPiece {
        state = state,
        vertex_count = vertexCount,
        face_count = faceCount,
        first_face = firstFace,
        name = name,
        active = active,
        vertices = verts,
        faces = faces,
    });
    same_layout!(ExplodedPiece {
        unit = unit,
        index = index,
        spin_z = angVelZ,
        spin_x = angVelX,
        spin_y = angVelY,
        velocity = vel_x,
        ticks = ticks,
        scale = scale,
        bits = bits,
        piece = rec,
    });
    same_layout!(DebrisCache { capacity = cap, base = base, cursor = cur });
    same_layout!(CacheChunk as DebrisCacheChunk { owner = owner, size = size });
    same_layout!(Frame as GafFrame { transparent = transparency });
    same_layout!(Face as PieceFrame { fill = fillColor, tex = ptr_10, flags = flags });
    same_layout!(Order { kind = kind, target = target, ticks = ticks, next = next });
    // SAFETY: as in `same_layout`.
    let game = unsafe { Game::at(0) };
    assert_eq!([game.debris().nth(0).addr(), game.debris_pieces().nth(0).addr()], [layout::Game::debris, layout::Game::slots]);
    assert_eq!([game.debris_vertices().nth(0).addr(), game.debris_faces().nth(0).addr()], [layout::Game::vertices, layout::Game::frames]);
    // SAFETY: as in `same_layout`.
    let (table, slot, shot) = unsafe { (DamageTable::at(0), WeaponSlot::at(0), Projectile::at(0)) };
    assert_eq!(DamageTable::SIZE, layout::DamageTable::SIZE);
    let ends = [table.first(), table.last(), table.end()].map(|end| end.addr() - layout::DamageTable::v);
    assert_eq!(ends, [layout::BlockVector::firstWord, layout::BlockVector::lastWord, layout::BlockVector::endWord]);
    assert_eq!(slot.aim_done().addr(), layout::UnitWeaponSlot::aimCob + 4);
    assert_eq!([shot.heading().addr(), shot.pitch().addr()], [layout::Projectile::angles + layout::Angles16::heading, layout::Projectile::angles + layout::Angles16::pitch]);
}

#[test]
fn the_records_of_orders_match_the_kits_layout() {
    same_layout!(Order {
        kind = kind,
        state = state,
        flags = flags,
        sub_flags = subFlags,
        wake_frame = wakeFrame,
        unit = unit,
        target = target,
        pos = pos,
        start = start,
        cached = cached,
        ticks = ticks,
        radius = radius,
        progress = progress,
        flags_42 = flags_42,
        created = created,
        next = next,
        attached = attached,
    });
    same_layout!(OrderTableEntry {
        value = value,
        notify = notify,
        draw_mask = drawMask,
        marker_anim = markerAnim,
        flags = flags,
        name = name,
    });
    same_layout!(Game { interface_type = interfaceType });
    same_layout!(Unit {
        second_list = list2,
        script = script,
        group = group,
        attacker = attacker,
        last_attacker_player = lastAttackerSlot,
        last_damage_kind = lastDamageType,
        health = health,
    });
    same_layout!(UnitDef {
        build_ids = ids,
        model_min = modelMinX,
        model_max = modelMaxX,
        model_height = height180,
        model_radius = radius184,
        energy_cost = energyCost,
        metal_cost = metalCost,
        build_time = buildtime,
        weapons = weapons,
        max_health = maxHealth,
        build_rate = buildRate,
        build_range = buildRange,
        leash_length = maneuverleashlength,
        attack_run_length = attackrunlength,
        kamikaze_distance = kamikazedistance,
        capacity = capacity,
        default_order = defaultmissiontype,
    });
    same_layout!(WeaponDef { energy_per_shot = energyPerShot, metal_per_shot = metalPerShot, reload_time = reloadTime });
    // SAFETY: as in `same_layout`.
    let (sim, order) = unsafe { (SimGlobals::at(0), Order::at(0)) };
    assert_eq!(sim.order_table().addr(), layout::SimGlobals::g_missionOrderTableVec);
    assert_eq!(order.link().addr(), layout::Order::link);
    assert_eq!(order.link().addr() + 4, layout::Order::target);
}

#[test]
fn the_computer_players_records_match_the_kits_layout() {
    same_layout!(Game { unit_def_count = unitDefCount, max_units_setting = maxUnitsSetting });
    same_layout!(SimGlobals { ai_commands_enabled = g_aiCommandsEnabled, player_ai = g_playerAI });
    same_layout!(Player { ai = ai, squads = groups });
    same_layout!(UnitDef {
        side = side,
        build_count = count,
        energy_make = energymake,
        extracts_metal = extractsMetal,
        wind_generator = windgenerator,
    });
    same_layout!(PlayerAi as PlayerAI {
        owner = owner,
        index = index,
        centre = centre,
        map_centre = center,
        builders = builders,
        last_tick = lastTick,
        land_spacing = spacing0,
        land_offset = offset0,
        land_margin = margin0,
        water_spacing = spacing1,
        water_offset = offset1,
        water_margin = margin1,
        search_radius = searchRadius,
        cells = cells,
        build_weights = vec_65,
        counts = counts,
        ratings = vec_8d,
        weights = weights,
        scales = vec_ad,
        scales_fixed = vec_bd,
        limits = values,
        limits_fixed = locked,
    });
    same_layout!(SquadManager {
        player = player,
        index = index,
        countdown = countdown,
        next_action = nextAction,
        timers = timers,
        cursor = cursor,
    });
    same_layout!(Squad as Group { owner = player, id = id, units = units });
    same_layout!(SquadTimer { owner = owner, squad = group, next = next, player = player });
    same_layout!(AssaultTimer { minimum = minimum, maximum = maximum, limit = limit, kind = kind, attacking = attacking });
    same_layout!(EscortTimer { other = other });
    same_layout!(SpatialTimer { best = best, probe = probe, step = step, best_rating = bestRating });
}

#[test]
fn the_units_match_the_kits_layout() {
    same_layout!(Game {
        unit_heads = f14353,
        hot_units = list_1435f,
        hot_radar = hotRadar,
        focus_unit = focusUnitId,
        auto_follow_flags = autoFollowFlags,
        models = types,
        unit_def_count = unitDefCount,
        unit_def_count_bits = unitDefCountBits,
        unit_defs_changed = unitDefEnumDirty,
        orders_panel_flags = flags_37ebe,
        max_units_setting = maxUnitsSetting,
        units_load_progress = loadPctUnits,
        build_list_count = buildListCount,
        build_lists = buildLists,
    });
    same_layout!(SimGlobals { factory_index = g_factoryIndex });
    same_layout!(Player { id = id, sync_tick = syncTick, first_index = firstIndex, last_index = lastIndex, share_vision = shareVision });
    same_layout!(Unit {
        bank = bank,
        references = head,
        hover_bob_phase = hoverBobPhase,
        owner = owner,
        health_percent = healthPercent,
        previous_health_percent = prevHealthPercent,
        unfinished_init_zero = unfinishedInitZero,
        sfx_occupy = unknown_10a,
        z_buffer_flag = zBufferFlag,
    });
    same_layout!(UnitDef {
        name = name,
        description = description,
        object_name = objectname,
        build_count = count,
        build_ids = ids,
        max_this_unit = maxThisUnit,
        radius = radius,
        max_slope_velocity = maxslopevelocity,
        corpse = corpse,
        economy = energymake,
        energy_make = energymake,
        energy_use = energyuse,
        metal_make = metalmake,
        extracts_metal = extractsMetal,
        wind_generator = windgenerator,
        tidal_generator = tidalgenerator,
        cloak_cost = cloakcost,
        cloak_cost_moving = cloakcostmoving,
        energy_storage = energystorage,
        metal_storage = metalstorage,
        heal_time = healtime,
        sound_category = soundcategory,
        build_angle = buildangle,
        sort_bias = sortbias,
        id = id,
        transport_capacity = transportcapacity,
        build_menu_page_count = buildMenuPageCount,
    });
    same_layout!(MovementClass {
        name = name,
        footprint = footprintX,
        max_water_depth = maxWaterDepth,
        min_water_depth = minWaterDepth,
        max_slope = maxSlope,
        bad_slope = badSlope,
        max_water_slope = maxWaterSlope,
        bad_water_slope = badWaterSlope,
    });
    same_layout!(PathOrderAttach { owner = owner, next = next, value = value });
    same_layout!(HotRadarSlot { unit_id = unitId, x = x, y = y });
    same_layout!(FactoryIndexEntry { live = live, last_tick = lastTick });
    same_layout!(BuildMenuPage { count = count });
    same_layout!(BuildMenuEntry { type_id = typeId, page = page, slot = slot, name = name });
    assert_eq!(FactoryIndex::SIZE, layout::FactoryIndex::SIZE);
    // SAFETY: as in `same_layout`.
    let (index, page) = unsafe { (FactoryIndex::at(0), BuildMenuPage::at(0)) };
    assert_eq!(index.entry(PlayerId::SECOND).factories().addr(), layout::FactoryIndexEntry::SIZE + layout::FactoryIndexEntry::factories);
    assert_eq!(page.entry(4).map(Record::addr), Some(layout::BuildMenuPage::entries + 4 * layout::BuildMenuEntry::SIZE));
    assert!(page.entry(5).is_none());
}
