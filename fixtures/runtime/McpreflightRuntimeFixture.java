package mcpreflight.fixture;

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
import net.fabricmc.fabric.api.event.lifecycle.v1.ServerTickEvents;
import net.fabricmc.loader.api.FabricLoader;
import net.minecraft.client.Minecraft;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.core.registries.Registries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.MinecraftServer;
import net.minecraft.server.level.ServerLevel;
import net.minecraft.world.clock.WorldClocks;
import net.minecraft.world.entity.Entity;
import net.minecraft.world.entity.EntitySpawnReason;
import net.minecraft.world.entity.EntityType;
import net.minecraft.world.entity.Mob;
import net.minecraft.world.item.Item;
import net.minecraft.world.item.ItemStack;
import net.minecraft.world.item.crafting.RecipeHolder;
import net.minecraft.world.level.GameType;
import net.minecraft.world.level.LevelSettings;
import net.minecraft.world.level.WorldDataConfiguration;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.levelgen.WorldOptions;
import net.minecraft.world.level.levelgen.presets.WorldPresets;

public final class McpreflightRuntimeFixture implements ClientModInitializer {
    private static final String RESULT_FILE = "mcpreflight-fixture-result.json";
    private final Map<String, String> results = new LinkedHashMap<>();
    private final AtomicBoolean worldLaunched = new AtomicBoolean(false);
    private final AtomicBoolean serverChecked = new AtomicBoolean(false);
    private final AtomicInteger serverTicks = new AtomicInteger(0);

    @Override
    public void onInitializeClient() {
        log("Initializing mcpreflight synthetic runtime fixture");
        ClientLifecycleEvents.CLIENT_STARTED.register(client -> {
            log("CLIENT_STARTED reached");
            runClientChecks();
            writeResults();
            if (worldLaunched.compareAndSet(false, true)) {
                client.execute(() -> launchSyntheticWorld(client));
            }
        });

        ServerTickEvents.END_SERVER_TICK.register(server -> {
            int tick = serverTicks.incrementAndGet();
            if (tick < 5 || !serverChecked.compareAndSet(false, true)) {
                return;
            }
            log("Running synthetic world checks on server tick " + tick);
            try {
                runServerWorldChecks(server);
            } catch (Throwable t) {
                log("Server world checks threw: " + t);
                t.printStackTrace(System.out);
            } finally {
                writeResults();
                log("Requesting clean client shutdown");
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
                    GameType.CREATIVE,
                    LevelSettings.DifficultySettings.DEFAULT,
                    true,
                    WorldDataConfiguration.DEFAULT);
            WorldOptions options = new WorldOptions(12345L, false, false);
            client.createWorldOpenFlows().createFreshLevel(
                    "mcpreflight-synthetic-world",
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

    private void runServerWorldChecks(MinecraftServer server) {
        ServerLevel overworld = server.overworld();
        overworld.getWeatherData().setRaining(false);
        overworld.getWeatherData().setThundering(false);
        overworld.getWeatherData().setClearWeatherTime(12000);

        var clockRegistry = server.registryAccess().lookupOrThrow(Registries.WORLD_CLOCK);
        var overworldClock = clockRegistry.getOrThrow(WorldClocks.OVERWORLD);

        checkShadowTrollDayNightShade(overworld, overworldClock);
        checkGraveyardHostileDayNightShade(overworld, overworldClock);
        checkReliableGlidersCrafting(server);
        checkReliableGlidersGliding(server);
    }

    private void clearColumn(ServerLevel level, int x, int z) {
        level.setBlockAndUpdate(new BlockPos(x, 64, z), Blocks.STONE.defaultBlockState());
        for (int y = 65; y <= 85; y++) {
            level.setBlockAndUpdate(new BlockPos(x, y, z), Blocks.AIR.defaultBlockState());
        }
    }

    private void checkShadowTrollDayNightShade(
            ServerLevel overworld, net.minecraft.core.Holder<net.minecraft.world.clock.WorldClock> overworldClock) {
        if (!FabricLoader.getInstance().isModLoaded("aerialhell")) {
            record("aerialhell.shadow_troll.day_night_shade", "SKIP", "aerialhell not loaded");
            return;
        }
        try {
            Optional<EntityType<?>> optType = BuiltInRegistries.ENTITY_TYPE.getOptional(
                    Identifier.parse("aerialhell:shadow_troll"));
            if (optType.isEmpty()) {
                record("aerialhell.shadow_troll.day_night_shade", "FAIL", "entity type missing");
                return;
            }
            clearColumn(overworld, 0, 0);
            Entity entity = optType.get().create(overworld, EntitySpawnReason.COMMAND);
            if (!(entity instanceof Mob mob)) {
                record("aerialhell.shadow_troll.day_night_shade", "FAIL", "created entity is not Mob: " + entity);
                return;
            }
            mob.setPos(0.5, 65.0, 0.5);
            Method bridge = Mob.class.getMethod("mcpreflight$invokeVanillaSunBurnTick");
            Method aiStep = mob.getClass().getMethod("aiStep");
            Method isDisappearing = mob.getClass().getMethod("isDisappearing");

            // 1. Daytime + open sky: bridge must return true and aiStep must trigger disappearing.
            overworld.clockManager().setTotalTicks(overworldClock, 6000L);
            boolean sunTrue = false;
            for (int i = 0; i < 300; i++) {
                if (Boolean.TRUE.equals(bridge.invoke(mob))) {
                    sunTrue = true;
                    break;
                }
            }
            boolean triggeredDisappear = false;
            for (int i = 0; i < 300; i++) {
                aiStep.invoke(mob);
                if (Boolean.TRUE.equals(isDisappearing.invoke(mob))) {
                    triggeredDisappear = true;
                    break;
                }
            }

            // 2. Daytime + shade (stone roof directly above): must never trigger sunburn tick.
            overworld.setBlockAndUpdate(new BlockPos(0, 69, 0), Blocks.STONE.defaultBlockState());
            boolean shadeAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(bridge.invoke(mob))) {
                    shadeAllFalse = false;
                    break;
                }
            }

            // 3. Nighttime + open sky: must never trigger sunburn tick.
            overworld.setBlockAndUpdate(new BlockPos(0, 69, 0), Blocks.AIR.defaultBlockState());
            overworld.clockManager().setTotalTicks(overworldClock, 18000L);
            boolean nightAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(bridge.invoke(mob))) {
                    nightAllFalse = false;
                    break;
                }
            }

            boolean ok = sunTrue && triggeredDisappear && shadeAllFalse && nightAllFalse;
            record("aerialhell.shadow_troll.day_night_shade", ok ? "PASS" : "FAIL",
                    "sunTrue=" + sunTrue + " triggeredDisappear=" + triggeredDisappear
                            + " shadeAllFalse=" + shadeAllFalse + " nightAllFalse=" + nightAllFalse);
        } catch (Throwable t) {
            record("aerialhell.shadow_troll.day_night_shade", "FAIL", t.toString());
        }
    }

    private void checkGraveyardHostileDayNightShade(
            ServerLevel overworld, net.minecraft.core.Holder<net.minecraft.world.clock.WorldClock> overworldClock) {
        if (!FabricLoader.getInstance().isModLoaded("graveyard")) {
            record("graveyard.hostile_entity.day_night_shade", "SKIP", "graveyard not loaded");
            return;
        }
        try {
            Optional<EntityType<?>> optType = BuiltInRegistries.ENTITY_TYPE.getOptional(
                    Identifier.parse("graveyard:ghoul"));
            if (optType.isEmpty()) {
                optType = BuiltInRegistries.ENTITY_TYPE.getOptional(Identifier.parse("graveyard:revenant"));
            }
            if (optType.isEmpty()) {
                record("graveyard.hostile_entity.day_night_shade", "FAIL", "graveyard hostile entity type missing");
                return;
            }
            clearColumn(overworld, 10, 0);
            Entity entity = optType.get().create(overworld, EntitySpawnReason.COMMAND);
            if (!(entity instanceof Mob mob)) {
                record("graveyard.hostile_entity.day_night_shade", "FAIL", "created entity is not Mob: " + entity);
                return;
            }
            mob.setPos(10.5, 65.0, 0.5);
            Class<?> gyBase = Class.forName("com.lion.graveyard.entities.HostileGraveyardEntity");
            Method gySunBurn = gyBase.getDeclaredMethod("isSunBurnTick");
            gySunBurn.setAccessible(true);

            // 1. Daytime + open sky
            overworld.clockManager().setTotalTicks(overworldClock, 6000L);
            boolean sunTrue = false;
            for (int i = 0; i < 300; i++) {
                if (Boolean.TRUE.equals(gySunBurn.invoke(mob))) {
                    sunTrue = true;
                    break;
                }
            }

            // 2. Daytime + shade
            overworld.setBlockAndUpdate(new BlockPos(10, 69, 0), Blocks.STONE.defaultBlockState());
            boolean shadeAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(gySunBurn.invoke(mob))) {
                    shadeAllFalse = false;
                    break;
                }
            }

            // 3. Nighttime + open sky
            overworld.setBlockAndUpdate(new BlockPos(10, 69, 0), Blocks.AIR.defaultBlockState());
            overworld.clockManager().setTotalTicks(overworldClock, 18000L);
            boolean nightAllFalse = true;
            for (int i = 0; i < 150; i++) {
                if (Boolean.TRUE.equals(gySunBurn.invoke(mob))) {
                    nightAllFalse = false;
                    break;
                }
            }

            boolean ok = sunTrue && shadeAllFalse && nightAllFalse;
            record("graveyard.hostile_entity.day_night_shade", ok ? "PASS" : "FAIL",
                    "sunTrue=" + sunTrue + " shadeAllFalse=" + shadeAllFalse + " nightAllFalse=" + nightAllFalse);
        } catch (Throwable t) {
            record("graveyard.hostile_entity.day_night_shade", "FAIL", t.toString());
        }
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
            Class<?> accessClass = Class.forName("com.evandev.reliable_gliders.api.GliderStateAccess");
            Class<?> stateClass = Class.forName("com.evandev.reliable_gliders.api.GlidingState");
            boolean playerImplements = accessClass.isAssignableFrom(net.minecraft.world.entity.player.Player.class);
            boolean hasEnumConstants = stateClass.isEnum() && stateClass.getEnumConstants().length > 0;
            boolean ok = itemPresent && !stack.isEmpty() && playerImplements && hasEnumConstants;
            record("reliable_gliders.gliding", ok ? "PASS" : "FAIL",
                    "itemPresent=" + itemPresent + " playerImplements=" + playerImplements
                            + " states=" + (hasEnumConstants ? stateClass.getEnumConstants().length : 0));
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
