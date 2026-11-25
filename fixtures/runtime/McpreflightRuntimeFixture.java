package mcpreflight.fixture;

import java.lang.reflect.Field;
import java.lang.reflect.Method;
import java.lang.reflect.Modifier;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.LinkedHashMap;
import java.util.Map;
import java.util.Optional;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicInteger;
import net.fabricmc.api.ClientModInitializer;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientLifecycleEvents;
import net.fabricmc.fabric.api.client.event.lifecycle.v1.ClientTickEvents;
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.client.gui.screens.TitleScreen;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Holder;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.InteractionHand;
import net.minecraft.world.clock.WorldClock;
import net.minecraft.world.clock.WorldClocks;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.entity.player.Player;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.crafting.RecipeHolder;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.LevelSettings;
import net.minecraft.world.level.WorldDataConfiguration;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.block.state.properties.BooleanProperty;
import net.minecraft.world.level.levelgen.WorldOptions;
import net.minecraft.world.level.levelgen.presets.WorldPresets;

public final class McpreflightRuntimeFixture implements ClientModInitializer {
    private static final String WORLD_DIR = "mcpreflight-synthetic-world";
    private static final String RESULT_FILE = "mcpreflight-fixture-result.json";
    private final Map<String, String> results = new LinkedHashMap<>();
    private final AtomicBoolean worldLaunched = new AtomicBoolean(false);
    private final AtomicBoolean clientStarted = new AtomicBoolean(false);
    private final AtomicInteger clientTicks = new AtomicInteger(0);
    private final AtomicInteger serverTicks = new AtomicInteger(0);

    // Multi-tick state for ThreadedLevelLightEngine settlement and save/reload cycle.
    private int stage = 0;
    private int nextStageTick = 5;
    private boolean waitingForDisconnect = false;
    private boolean reloadRequested = false;
    private boolean confirmClicked = false;
    private int reloadVerifyTick = -1;

    private Mob shadowTroll;
    private Mob graveyardMob;
    private Method invokerBridge;
    private Method gySunBurn;
    private Holder<WorldClock> overworldClock;
    private boolean trollSunTrue;
    private boolean trollTriggeredDisappear;
    private boolean trollShadeAllFalse;
    private boolean gySunTrue;
    private boolean gyShadeAllFalse;

    // Persisted block coordinates for save/reload verification.
    private static final BlockPos POS_SMOLDERING_TRUE = new BlockPos(20, 65, 0);
    private static final BlockPos POS_SMOLDERING_FALSE = new BlockPos(21, 65, 0);
    private static final BlockPos POS_HERRINGBONE = new BlockPos(22, 65, 0);
    private Block placedSmolderingBlock;
    private Block placedHerringboneBlock;
    private BooleanProperty smolderingProperty;

    @Override
    public void onInitializeClient() {
        log("Initializing mcpreflight synthetic runtime fixture");
        ClientLifecycleEvents.CLIENT_STARTED.register(client -> {
            log("CLIENT_STARTED reached");
            runClientChecks();
            writeResults();
            clientStarted.set(true);
        });

        ClientTickEvents.END_CLIENT_TICK.register(client -> {
            if (clientStarted.get() && !worldLaunched.get()) {
                if (!confirmClicked) {
                    return;
                }
                try {
                    client.getModelManager().getBlockStateModelSet();
                } catch (Throwable notReadyYet) {
                    return;
                }
                if (clientTicks.incrementAndGet() >= 20 && worldLaunched.compareAndSet(false, true)) {
                    log("TitleScreen + ModelManager ready after 20 ticks; launching synthetic world");
                    launchSyntheticWorld(client);
                }
                return;
            }
            if (waitingForDisconnect && !reloadRequested && client.getSingleplayerServer() == null) {
                reloadRequested = true;
                log("Integrated server stopped after save; reopening world from disk");
                client.createWorldOpenFlows().openWorld(WORLD_DIR, () -> {
                    log("openWorld cancelled callback invoked");
                    record("world.save_and_reload", "FAIL", "openWorld cancelled");
                    writeResults();
                    client.stop();
                });
            }
        });

        net.fabricmc.fabric.api.client.screen.v1.ScreenEvents.AFTER_INIT.register((client, screen, w, h) -> {
            if (screen instanceof TitleScreen && !confirmClicked) {
                confirmClicked = true;
                log("TitleScreen initialized");
            }
            if (worldLaunched.get() && client.getSingleplayerServer() == null && screen != null) {
                String sname = screen.getClass().getName();
                if (sname.contains("Confirm")) {
                    for (var child : screen.children()) {
                        if (child instanceof net.minecraft.client.gui.components.Button btn) {
                            String txt = btn.getMessage().getString().toLowerCase(java.util.Locale.ROOT);
                            if (txt.contains("proceed") || txt.contains("know") || txt.contains("yes")) {
                                log("Auto-confirming world dialog (" + sname + "): " + btn.getMessage().getString());
                                client.execute(() -> btn.onPress(new net.minecraft.client.input.KeyEvent(0, 0, 0)));
                                break;
                            }
                        }
                    }
                }
            }
        });

        ServerTickEvents.END_SERVER_TICK.register(server -> {
            int tick = serverTicks.incrementAndGet();
            if (reloadRequested) {
                if (reloadVerifyTick < 0) {
                    reloadVerifyTick = tick + 4;
                    return;
                }
                if (stage == 4 || tick < reloadVerifyTick) {
                    return;
                }
                stage = 4;
                try {
                    verifyReloadedWorld(server);
                } catch (Throwable t) {
                    record("world.save_and_reload", "FAIL", t.toString());
                } finally {
                    writeResults();
                    log("Requesting clean client shutdown after reload verification");
                    Minecraft.getInstance().execute(() -> Minecraft.getInstance().stop());
                }
                return;
            }
            if (stage >= 3 || tick < nextStageTick) {
                return;
            }
            if (stage == 0 && server.getPlayerList().getPlayers().isEmpty() && tick < 200) {
                return;
            }
            try {
                if (stage == 0) {
                    runStage0DaylightAndPlaceRoofs(server, tick);
                } else if (stage == 1) {
                    runStage1ShadeAndSwitchToNight(server, tick);
                } else if (stage == 2) {
                    runStage2NightGlidersSmolderingAndSave(server, tick);
                }
            } catch (Throwable t) {
                log("Server stage " + stage + " threw: " + t);
                t.printStackTrace(System.out);
                stage = 4;
                writeResults();
                Minecraft.getInstance().execute(() -> Minecraft.getInstance().stop());
            }
        });
    }

    private void runClientChecks() {
        checkMixinBridge();
        checkEntityRegistration();
        checkEmiEntrypoints();
    }

    private void checkMixinBridge() {
        boolean aerialLoaded = FabricLoader.getInstance().isModLoaded("aerialhell");
        boolean graveyardLoaded = FabricLoader.getInstance().isModLoaded("graveyard");
        if (!aerialLoaded || !graveyardLoaded) {
            record("aerialhell.graveyard.mixin_bridge", "SKIP",
                    "aerialhell=" + aerialLoaded + ", graveyard=" + graveyardLoaded);
            return;
        }
        try {
            Method vanilla = Mob.class.getDeclaredMethod("isSunBurnTick");
            int vMods = vanilla.getModifiers();
            boolean vanillaPrivate = Modifier.isPrivate(vMods) && !Modifier.isFinal(vMods);

            Class<?> invokerIface = Class.forName("fr.factionbedrock.aerialhell.Mixin.MobSunBurnInvoker");
            boolean implementsInvoker = invokerIface.isInterface() && invokerIface.isAssignableFrom(Mob.class);
            Method bridge = Mob.class.getMethod("mcpreflight$invokeVanillaSunBurnTick");
            boolean bridgePublic = Modifier.isPublic(bridge.getModifiers()) && bridge.getReturnType() == boolean.class;

            Class<?> graveyardHostile = Class.forName("com.lion.graveyard.entities.HostileGraveyardEntity");
            Method gyMethod = graveyardHostile.getDeclaredMethod("isSunBurnTick");
            boolean gyProtected = Modifier.isProtected(gyMethod.getModifiers());

            boolean ok = vanillaPrivate && implementsInvoker && bridgePublic && gyProtected;
            record("aerialhell.graveyard.mixin_bridge", ok ? "PASS" : "FAIL",
                    "vanillaPrivate=" + vanillaPrivate + " implementsInvoker=" + implementsInvoker
                            + " bridgePublic=" + bridgePublic + " gyProtected=" + gyProtected);
        } catch (Throwable t) {
            record("aerialhell.graveyard.mixin_bridge", "FAIL", t.toString());
        }
    }

    private void checkEntityRegistration() {
        boolean aerialLoaded = FabricLoader.getInstance().isModLoaded("aerialhell");
        boolean graveyardLoaded = FabricLoader.getInstance().isModLoaded("graveyard");
        if (!aerialLoaded || !graveyardLoaded) {
            record("aerialhell.graveyard.entity_registration", "SKIP",
                    "aerialhell=" + aerialLoaded + ", graveyard=" + graveyardLoaded);
            return;
        }
        try {
            boolean hasShadowTroll = BuiltInRegistries.ENTITY_TYPE.containsKey(Identifier.parse("aerialhell:shadow_troll"));
            boolean hasGhoul = BuiltInRegistries.ENTITY_TYPE.containsKey(Identifier.parse("graveyard:ghoul"));
            boolean hasRevenant = BuiltInRegistries.ENTITY_TYPE.containsKey(Identifier.parse("graveyard:revenant"));
            boolean hasSkelCreeper = BuiltInRegistries.ENTITY_TYPE.containsKey(Identifier.parse("graveyard:skeleton_creeper"));
            boolean ok = hasShadowTroll && (hasGhoul || hasRevenant || hasSkelCreeper);
            record("aerialhell.graveyard.entity_registration", ok ? "PASS" : "FAIL",
                    "shadow_troll=" + hasShadowTroll + " ghoul=" + hasGhoul
                            + " revenant=" + hasRevenant + " skeleton_creeper=" + hasSkelCreeper);
        } catch (Throwable t) {
            record("aerialhell.graveyard.entity_registration", "FAIL", t.toString());
        }
    }

    private void checkEmiEntrypoints() {
        if (!FabricLoader.getInstance().isModLoaded("reliable_gliders")) {
            record("reliable_gliders.emi_reload", "SKIP", "reliable_gliders not loaded");
            record("reliable_gliders.emi_anvil", "SKIP", "reliable_gliders not loaded");
            return;
        }
        boolean emiLoaded = FabricLoader.getInstance().isModLoaded("emi");
        try {
            var containers = FabricLoader.getInstance().getEntrypointContainers("emi", Object.class);
            boolean rgStillDeclared = containers.stream()
                    .anyMatch(c -> "reliable_gliders".equals(c.getProvider().getMetadata().getId()));
            log("EMI loaded=" + emiLoaded + ", emi entrypoint containers=" + containers.size()
                    + ", reliable_gliders_declared=" + rgStillDeclared);
            if (!emiLoaded) {
                record("reliable_gliders.emi_reload", "SKIP", "EMI not installed in instance; JEI used instead");
                record("reliable_gliders.emi_anvil", "SKIP", "EMI not installed in instance");
            } else {
                record("reliable_gliders.emi_reload", rgStillDeclared ? "FAIL" : "PASS",
                        "rgStillDeclared=" + rgStillDeclared);
                record("reliable_gliders.emi_anvil", "SKIP", "metadata mitigation does not provide EMI anvil plugin");
            }
        } catch (Throwable t) {
            record("reliable_gliders.emi_reload", "FAIL", t.toString());
            record("reliable_gliders.emi_anvil", "SKIP", "emi_reload failed");
        }
    }

    private void launchSyntheticWorld(Minecraft client) {
        try {
            log("Launching synthetic flat singleplayer world");
            LevelSettings settings = new LevelSettings(
                    "mcpreflight-synthetic",
                    GameType.SURVIVAL,
                    LevelSettings.DifficultySettings.DEFAULT,
                    true,
                    WorldDataConfiguration.DEFAULT);
            WorldOptions options = new WorldOptions(12345L, false, false);
            client.createWorldOpenFlows().createFreshLevel(
                    WORLD_DIR,
                    settings,
                    options,
                    WorldPresets::createTestWorldDimensions,
                    null);
        } catch (Throwable t) {
            log("Failed to launch synthetic world: " + t);
            t.printStackTrace(System.out);
            writeResults();
            client.stop();
        }
    }

    private void clearColumn(ServerLevel level, int cx, int cz) {
        for (int dx = -1; dx <= 1; dx++) {
            for (int dz = -1; dz <= 1; dz++) {
                level.setBlockAndUpdate(new BlockPos(cx + dx, 64, cz + dz), Blocks.STONE.defaultBlockState());
                for (int y = 65; y <= 85; y++) {
                    level.setBlockAndUpdate(new BlockPos(cx + dx, y, cz + dz), Blocks.AIR.defaultBlockState());
                }
            }
        }
    }

    private void setRoof(ServerLevel level, int cx, int cz, boolean solid) {
        var state = solid ? Blocks.STONE.defaultBlockState() : Blocks.AIR.defaultBlockState();
        for (int dx = -1; dx <= 1; dx++) {
            for (int dz = -1; dz <= 1; dz++) {
                level.setBlockAndUpdate(new BlockPos(cx + dx, 69, cz + dz), state);
            }
        }
    }

    private void runStage0DaylightAndPlaceRoofs(MinecraftServer server, int tick) throws Exception {
        log("Stage 0 (daylight) on server tick " + tick);
        ServerLevel overworld = server.overworld();
        overworld.getWeatherData().setRaining(false);
        overworld.getWeatherData().setThundering(false);
        overworld.getWeatherData().setClearWeatherTime(12000);
        var clockRegistry = server.registryAccess().lookupOrThrow(Registries.WORLD_CLOCK);
        overworldClock = clockRegistry.getOrThrow(WorldClocks.OVERWORLD);
        overworld.clockManager().setTotalTicks(overworldClock, 6000L);

        if (FabricLoader.getInstance().isModLoaded("aerialhell")) {
            Optional<EntityType<?>> optType = BuiltInRegistries.ENTITY_TYPE.getOptional(
                    Identifier.parse("aerialhell:shadow_troll"));
            if (optType.isPresent()) {
                clearColumn(overworld, 0, 0);
                Entity entity = optType.get().create(overworld, EntitySpawnReason.COMMAND);
                if (entity instanceof Mob mob) {
                    shadowTroll = mob;
                    shadowTroll.setPos(0.5, 65.0, 0.5);
                    invokerBridge = Mob.class.getMethod("mcpreflight$invokeVanillaSunBurnTick");
                    Method aiStep = shadowTroll.getClass().getMethod("aiStep");
                    Method isDisappearing = shadowTroll.getClass().getMethod("isDisappearing");
                    for (int i = 0; i < 300; i++) {
                        if (Boolean.TRUE.equals(invokerBridge.invoke(shadowTroll))) {
                            trollSunTrue = true;
                            break;
                        }
                    }
                    for (int i = 0; i < 300; i++) {
                        aiStep.invoke(shadowTroll);
                        if (Boolean.TRUE.equals(isDisappearing.invoke(shadowTroll))) {
                            trollTriggeredDisappear = true;
                            break;
                        }
                    }
                    setRoof(overworld, 0, 0, true);
                }
            }
        }

        if (FabricLoader.getInstance().isModLoaded("graveyard")) {
            Optional<EntityType<?>> optType = BuiltInRegistries.ENTITY_TYPE.getOptional(
                    Identifier.parse("graveyard:ghoul"));
            if (optType.isEmpty()) {
                optType = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse("graveyard:revenant"));
            }
            if (optType.isPresent()) {
                clearColumn(overworld, 10, 0);
                Entity entity = optType.get().create(overworld, EntitySpawnReason.COMMAND);
                if (entity instanceof Mob mob) {
                    graveyardMob = mob;
                    graveyardMob.setPos(10.5, 65.0, 0.5);
                    Class<?> gyBase = Class.forName("com.lion.graveyard.entities.HostileGraveyardEntity");
                    gySunBurn = gyBase.getDeclaredMethod("isSunBurnTick");
                    gySunBurn.setAccessible(true);
                    for (int i = 0; i < 300; i++) {
                        if (Boolean.TRUE.equals(gySunBurn.invoke(graveyardMob))) {
                            gySunTrue = true;
                            break;
                        }
                    }
                    setRoof(overworld, 10, 0, true);
                }
            }
        }

        stage = 1;
        nextStageTick = tick + 6;
    }

    private void runStage1ShadeAndSwitchToNight(MinecraftServer server, int tick) throws Exception {
        log("Stage 1 (shade) on server tick " + tick);
        ServerLevel overworld = server.overworld();

        if (shadowTroll != null && invokerBridge != null) {
            trollShadeAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(invokerBridge.invoke(shadowTroll))) {
                    trollShadeAllFalse = false;
                    break;
                }
            }
            setRoof(overworld, 0, 0, false);
        }

        if (graveyardMob != null && gySunBurn != null) {
            gyShadeAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(gySunBurn.invoke(graveyardMob))) {
                    gyShadeAllFalse = false;
                    break;
                }
            }
            setRoof(overworld, 10, 0, false);
        }

        overworld.clockManager().setTotalTicks(overworldClock, 18000L);
        stage = 2;
        nextStageTick = tick + 6;
    }

    private void runStage2NightGlidersSmolderingAndSave(MinecraftServer server, int tick) throws Exception {
        log("Stage 2 (night + gliders + smoldering/PFM + save) on server tick " + tick);

        if (!FabricLoader.getInstance().isModLoaded("aerialhell")) {
            record("aerialhell.shadow_troll.day_night_shade", "SKIP", "aerialhell not loaded");
        } else if (shadowTroll == null || invokerBridge == null) {
            record("aerialhell.shadow_troll.day_night_shade", "FAIL", "shadow troll not created");
        } else {
            boolean nightAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(invokerBridge.invoke(shadowTroll))) {
                    nightAllFalse = false;
                    break;
                }
            }
            boolean ok = trollSunTrue && trollTriggeredDisappear && trollShadeAllFalse && nightAllFalse;
            record("aerialhell.shadow_troll.day_night_shade", ok ? "PASS" : "FAIL",
                    "sunTrue=" + trollSunTrue + " triggeredDisappear=" + trollTriggeredDisappear
                            + " shadeAllFalse=" + trollShadeAllFalse + " nightAllFalse=" + nightAllFalse);
        }

        if (!FabricLoader.getInstance().isModLoaded("graveyard")) {
            record("graveyard.hostile_entity.day_night_shade", "SKIP", "graveyard not loaded");
        } else if (graveyardMob == null || gySunBurn == null) {
            record("graveyard.hostile_entity.day_night_shade", "FAIL", "graveyard mob not created");
        } else {
            boolean nightAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(gySunBurn.invoke(graveyardMob))) {
                    nightAllFalse = false;
                    break;
                }
            }
            boolean ok = gySunTrue && gyShadeAllFalse && nightAllFalse;
            record("graveyard.hostile_entity.day_night_shade", ok ? "PASS" : "FAIL",
                    "sunTrue=" + gySunTrue + " shadeAllFalse=" + gyShadeAllFalse + " nightAllFalse=" + nightAllFalse);
        }

        checkReliableGlidersCrafting(server);
        checkReliableGlidersGliding(server);
        checkSmolderingAndPfm(server.overworld());

        stage = 3;
        writeResults();
        log("Saving synthetic world and disconnecting to verify save/reload persistence");
        server.saveEverything(false, true, true);
        waitingForDisconnect = true;
        Minecraft.getInstance().execute(() -> Minecraft.getInstance().disconnect(new TitleScreen(), false));
    }

    private void checkSmolderingAndPfm(ServerLevel overworld) {
        boolean gyLoaded = FabricLoader.getInstance().isModLoaded("graveyard");
        boolean pfmLoaded = FabricLoader.getInstance().isModLoaded("pfm");
        if (!gyLoaded || !pfmLoaded) {
            record("graveyard.pfm.smoldering_wood_light", "SKIP",
                    "graveyard=" + gyLoaded + ", pfm=" + pfmLoaded);
            return;
        }
        try {
            Class<?> smolderingClass = Class.forName("com.lion.graveyard.blocks.SmolderingWood");
            Field propField = smolderingClass.getField("SMOLDERING");
            smolderingProperty = (BooleanProperty) propField.get(null);
            Method lightMethod = smolderingClass.getMethod("light", BlockState.class);

            Block smolderingBlock = null;
            Block herringboneBlock = null;
            String smolderingId = null;
            String herringboneId = null;

            for (var entry : BuiltInRegistries.BLOCK.entrySet()) {
                Identifier id = entry.getKey().identifier();
                Block b = entry.getValue();
                if (smolderingBlock == null
                        && "graveyard".equals(id.getNamespace())
                        && b.defaultBlockState().hasProperty(smolderingProperty)) {
                    smolderingBlock = b;
                    smolderingId = id.toString();
                }
                if (b.getClass().getName().equals("com.unlikepaladin.pfm.blocks.HerringbonePlankBlock")) {
                    if (herringboneBlock == null || id.getPath().contains("smoldering") || id.getPath().contains("scorched")) {
                        herringboneBlock = b;
                        herringboneId = id.toString();
                    }
                }
            }

            if (smolderingBlock == null || herringboneBlock == null) {
                record("graveyard.pfm.smoldering_wood_light", "FAIL",
                        "smolderingBlock=" + smolderingId + " herringboneBlock=" + herringboneId);
                return;
            }

            BlockState stateTrue = smolderingBlock.defaultBlockState().setValue(smolderingProperty, true);
            BlockState stateFalse = smolderingBlock.defaultBlockState().setValue(smolderingProperty, false);
            BlockState stateHerringbone = herringboneBlock.defaultBlockState();

            int lightTrue = (Integer) lightMethod.invoke(null, stateTrue);
            int lightFalse = (Integer) lightMethod.invoke(null, stateFalse);
            int lightHerringbone = (Integer) lightMethod.invoke(null, stateHerringbone);
            boolean hbHasNoSmoldering = !stateHerringbone.hasProperty(smolderingProperty);
            boolean emissionOk = stateTrue.getLightEmission() == 3
                    && stateFalse.getLightEmission() == 0
                    && stateHerringbone.getLightEmission() == 0;

            // Place blocks and exercise state transition false -> true in the live world.
            overworld.setBlockAndUpdate(POS_SMOLDERING_TRUE, stateFalse);
            overworld.setBlockAndUpdate(POS_SMOLDERING_TRUE, stateTrue);
            overworld.setBlockAndUpdate(POS_SMOLDERING_FALSE, stateFalse);
            overworld.setBlockAndUpdate(POS_HERRINGBONE, stateHerringbone);

            BlockState readTrue = overworld.getBlockState(POS_SMOLDERING_TRUE);
            BlockState readFalse = overworld.getBlockState(POS_SMOLDERING_FALSE);
            BlockState readHb = overworld.getBlockState(POS_HERRINGBONE);
            boolean placedOk = readTrue.getBlock() == smolderingBlock
                    && Boolean.TRUE.equals(readTrue.getValue(smolderingProperty))
                    && readTrue.getLightEmission() == 3
                    && readFalse.getBlock() == smolderingBlock
                    && Boolean.FALSE.equals(readFalse.getValue(smolderingProperty))
                    && readFalse.getLightEmission() == 0
                    && readHb.getBlock() == herringboneBlock
                    && readHb.getLightEmission() == 0;

            placedSmolderingBlock = smolderingBlock;
            placedHerringboneBlock = herringboneBlock;

            boolean ok = lightTrue == 3 && lightFalse == 0 && lightHerringbone == 0
                    && hbHasNoSmoldering && emissionOk && placedOk;
            record("graveyard.pfm.smoldering_wood_light", ok ? "PASS" : "FAIL",
                    "smoldering=" + smolderingId + " herringbone=" + herringboneId
                            + " lightTrue=" + lightTrue + " lightFalse=" + lightFalse
                            + " lightHb=" + lightHerringbone + " placedOk=" + placedOk);
        } catch (Throwable t) {
            record("graveyard.pfm.smoldering_wood_light", "FAIL", t.toString());
        }
    }

    private void verifyReloadedWorld(MinecraftServer server) {
        ServerLevel overworld = server.overworld();
        if (placedSmolderingBlock == null || placedHerringboneBlock == null || smolderingProperty == null) {
            // Still verify the world reloaded cleanly with a stone floor block.
            boolean ok = overworld.getBlockState(new BlockPos(0, 64, 0)).is(Blocks.STONE);
            record("world.save_and_reload", ok ? "PASS" : "FAIL", "reloaded_stone_floor=" + ok);
            return;
        }
        BlockState readTrue = overworld.getBlockState(POS_SMOLDERING_TRUE);
        BlockState readFalse = overworld.getBlockState(POS_SMOLDERING_FALSE);
        BlockState readHb = overworld.getBlockState(POS_HERRINGBONE);
        boolean ok = readTrue.getBlock() == placedSmolderingBlock
                && Boolean.TRUE.equals(readTrue.getValue(smolderingProperty))
                && readTrue.getLightEmission() == 3
                && readFalse.getBlock() == placedSmolderingBlock
                && Boolean.FALSE.equals(readFalse.getValue(smolderingProperty))
                && readFalse.getLightEmission() == 0
                && readHb.getBlock() == placedHerringboneBlock
                && readHb.getLightEmission() == 0;
        record("world.save_and_reload", ok ? "PASS" : "FAIL",
                "persistedTrue=" + (readTrue.getBlock() == placedSmolderingBlock)
                        + " persistedFalse=" + (readFalse.getBlock() == placedSmolderingBlock)
                        + " persistedHb=" + (readHb.getBlock() == placedHerringboneBlock));
    }

    private void checkReliableGlidersCrafting(MinecraftServer server) {
        if (!FabricLoader.getInstance().isModLoaded("reliable_gliders")) {
            record("reliable_gliders.conventional_crafting", "SKIP", "reliable_gliders not loaded");
            return;
        }
        try {
            boolean hasGliderRecipe = false;
            boolean hasDyeRecipe = false;
            for (RecipeHolder<?> holder : server.getRecipeManager().getRecipes()) {
                String id = holder.id().identifier().toString();
                if ("reliable_gliders:glider".equals(id)) {
                    hasGliderRecipe = true;
                } else if ("reliable_gliders:glider_dye".equals(id)) {
                    hasDyeRecipe = true;
                }
            }
            boolean ok = hasGliderRecipe && hasDyeRecipe;
            record("reliable_gliders.conventional_crafting", ok ? "PASS" : "FAIL",
                    "glider=" + hasGliderRecipe + " glider_dye=" + hasDyeRecipe);
        } catch (Throwable t) {
            record("reliable_gliders.conventional_crafting", "FAIL", t.toString());
        }
    }

    private void checkReliableGlidersGliding(MinecraftServer server) {
        if (!FabricLoader.getInstance().isModLoaded("reliable_gliders")) {
            record("reliable_gliders.gliding", "SKIP", "reliable_gliders not loaded");
            return;
        }
        try {
            Optional<Item> optItem = BuiltInRegistries.ITEM.getOptional(Identifier.parse("reliable_gliders:glider"));
            boolean itemPresent = optItem.isPresent();
            ItemStack stack = itemPresent ? new ItemStack(optItem.get()) : ItemStack.EMPTY;
            Class<?> stateClass = Class.forName("com.evandev.reliable_gliders.api.GlidingState");
            Method receiveClientState = stateClass.getMethod("receiveClientState", Player.class, boolean.class);
            Method wasGliding = stateClass.getMethod("wasGliding", Player.class);
            Method isGliding = stateClass.getMethod("isGliding", Player.class);
            Method getGliderStack = stateClass.getMethod("getGliderStack", Player.class);
            var players = server.getPlayerList().getPlayers();
            if (players.isEmpty()) {
                record("reliable_gliders.gliding", "FAIL", "no player connected in synthetic world");
                return;
            }
            var player = players.getFirst();
            player.setPos(player.getX(), 100.0, player.getZ());
            player.setOnGround(false);
            player.setItemInHand(InteractionHand.MAIN_HAND, stack);
            ItemStack found = (ItemStack) getGliderStack.invoke(null, player);
            receiveClientState.invoke(null, player, true);
            boolean wasOn = Boolean.TRUE.equals(wasGliding.invoke(null, player));
            boolean isOn = Boolean.TRUE.equals(isGliding.invoke(null, player));
            player.setOnGround(true);
            receiveClientState.invoke(null, player, false);
            boolean isOff = Boolean.FALSE.equals(isGliding.invoke(null, player))
                    && Boolean.FALSE.equals(wasGliding.invoke(null, player));
            boolean ok = itemPresent && !stack.isEmpty() && !found.isEmpty() && wasOn && isOn && isOff;
            record("reliable_gliders.gliding", ok ? "PASS" : "FAIL",
                    "itemPresent=" + itemPresent + " foundGlider=" + !found.isEmpty()
                            + " wasOn=" + wasOn + " isOn=" + isOn + " isOff=" + isOff);
        } catch (Throwable t) {
            record("reliable_gliders.gliding", "FAIL", t.toString());
        }
    }

    private void record(String id, String status, String detail) {
        results.put(id, status);
        log("CASE " + id + " => " + status + " (" + detail + ")");
    }

    private void writeResults() {
        StringBuilder sb = new StringBuilder();
        sb.append("{\"schema\":\"mcpreflight-synthetic-fixture/v1\",\"cases\":[");
        boolean first = true;
        for (Map.Entry<String, String> entry : results.entrySet()) {
            if (!first) sb.append(',');
            first = false;
            sb.append("{\"id\":\"").append(entry.getKey())
              .append("\",\"status\":\"").append(entry.getValue()).append("\"}");
        }
        sb.append("]}\n");
        try {
            Files.writeString(Path.of(RESULT_FILE), sb.toString(), StandardCharsets.UTF_8);
        } catch (Exception e) {
            log("Failed to write " + RESULT_FILE + ": " + e);
        }
    }

    private static void log(String message) {
        System.out.println("[mcpreflight-fixture] " + message);
    }
}
