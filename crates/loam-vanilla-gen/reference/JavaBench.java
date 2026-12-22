import com.mojang.serialization.Lifecycle;
import java.lang.invoke.*;
import java.util.*;
import java.util.concurrent.*;
import net.minecraft.core.*;
import net.minecraft.core.registries.Registries;
import net.minecraft.util.context.ContextMap;
import net.minecraft.world.level.*;
import net.minecraft.world.level.biome.*;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.chunk.*;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.blending.Blender;
import net.minecraft.world.level.levelgen.densityfunction.*;
import net.minecraft.world.level.levelgen.carver.WorldCarver;

/** Vanilla noise biomes, block biomes, carving mask, density, aquifer, rules and heightmaps for a grid of chunks. */
public class JavaBench {
  static RandomState rs; static NoiseGeneratorSettings settings; static PalettedContainerFactory factory;
  static MultiNoiseBiomeSource source; static NoiseBasedChunkGenerator gen; static MethodHandle doNoise; static Aquifer.FluidPicker picker;
  static final LevelHeightAccessor H = LevelHeightAccessor.create(-64, 384);
  static ProtoChunk[][] biomes(int x0,int z0,int n) throws Throwable {
    var g=new ProtoChunk[n+2][n+2];
    for(int x=0;x<n+2;x++)for(int z=0;z<n+2;z++){ g[x][z]=new ProtoChunk(new ChunkPos(x0+x-1,z0+z-1),UpgradeData.EMPTY,H,factory,null);
      doNoise.invoke((ChunkGenerator)gen,Blender.empty(),rs,g[x][z],factory);} return g; }
  static long run(int x0,int z0,int n,long[] t,long[] sum) throws Throwable {
    long a=System.nanoTime(); var g=biomes(x0,z0,n); t[0]+=(System.nanoTime()-a)*n*n/((n+2)*(n+2));
    var carverBiomes=new ConcurrentHashMap<Long,Iterable<Holder<WorldCarver>>>();
    for(int i=0;i<n;i++)for(int j=0;j<n;j++){
      ProtoChunk c=g[i+1][j+1]; long b=System.nanoTime(); final int cx=x0+i,cz=z0+j;
      NoiseBiomeResolver nb=(qx,qy,qz)->g[(qx>>2)-x0+1][(qz>>2)-z0+1].getNoiseBiomeChunk().getNoiseBiome(qx,qy,qz);
      c.fillBiomes(new CachedChunkBiomeResolver(c,nb,BiomeManager.obfuscateSeed(rs.seed())));c.setPersistedStatus(net.minecraft.world.level.chunk.status.ChunkStatus.BIOMES);
      long d=System.nanoTime(); t[1]+=d-b;
      var volume=new DensityVolume(16,384,16,cx*16,-64,cz*16);
      var fields=ContextMap.builder().set(Beardifier.CONTEXT_KEY,Beardifier.EMPTY).build();
      Set<Holder<Biome>> set=new HashSet<>(); c.collectBiomesInPalette(set);
      try(NoiseChunk nc=new NoiseChunk(rs,volume,fields,settings.noiseRouter().finalDensity(),settings.aquifers().get(),picker)){
        long e=System.nanoTime(); t[3]+=e-d;
        var resolver=source.createResolver(settings.noiseRouter().createClimateSampler(nc.cachingSamplers()));
        CarvingMask mask=new CarvingMask(-64,319); var random=new WorldgenRandom(new LegacyRandomSource(0L));
        for(int dx=-8;dx<=8;dx++)for(int dz=-8;dz<=8;dz++){ var src=new ChunkPos(cx+dx,cz+dz); int index=0;
          var list=carverBiomes.computeIfAbsent(src.pack(),k->(Iterable)gen.getBiomeGenerationSettings(resolver.getNoiseBiome(QuartPos.fromBlock(src.getMinBlockX()),0,QuartPos.fromBlock(src.getMinBlockZ()))).getCarvers());
          for(var h:list){ WorldCarver w=(WorldCarver)((Holder)h).value(); random.setLargeFeatureSeed(rs.seed()+index,src.x(),src.z()); if(w.isStartChunk(random)) w.carve(rs.verticalAnchors(),random,new ChunkPos(cx,cz),src,mask); index++; } }
        long f=System.nanoTime(); t[2]+=f-e;
        new ChunkTerrainBuilder(rs,nc.cachingSamplers(),nc.volumeWithBlocks(),settings.materialRule().value(),c,set).fillChunk(c,nc,mask.isEmpty()?null:mask);
        t[4]+=System.nanoTime()-f; }
      sum[0]+=c.getHeight(Heightmap.Types.WORLD_SURFACE_WG,3,5);
    } return System.nanoTime()-a; }
  public static void main(String[] a) throws Throwable {
    net.minecraft.SharedConstants.tryDetectVersion(); net.minecraft.server.Bootstrap.bootStrap();
    var lookup=net.minecraft.data.registries.VanillaRegistries.createWorldLookup();
    var holder=lookup.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD); settings=holder.value();
    var reg=new MappedRegistry<Biome>(Registries.BIOME,Lifecycle.stable());
    lookup.lookupOrThrow(Registries.BIOME).listElements().forEach(h->reg.register(h.key(),h.value(),RegistrationInfo.BUILT_IN)); reg.freeze();
    factory=PalettedContainerFactory.create(reg);
    source=MultiNoiseBiomeSource.createFromPreset(lookup.lookupOrThrow(Registries.MULTI_NOISE_BIOME_SOURCE_PARAMETER_LIST).getOrThrow(MultiNoiseBiomeSourceParameterLists.OVERWORLD));
    gen=new NoiseBasedChunkGenerator(source,holder);
    rs=RandomState.createForTesting(lookup.lookupOrThrow(Registries.NOISE),1L,settings);
    var m=ChunkGenerator.class.getDeclaredMethod("doCreateNoiseBiomes",Blender.class,RandomState.class,ProtoChunk.class,PalettedContainerFactory.class); m.setAccessible(true); doNoise=MethodHandles.lookup().unreflect(m);
    int sea=settings.seaLevel(); var lava=new Aquifer.FluidStatus(-54,Blocks.LAVA.defaultBlockState()); var seaS=new Aquifer.FluidStatus(sea,settings.defaultFluid());
    picker=(x,y,z)->y<Math.min(-54,sea)?lava:seaS;
    int n=8, threads=Integer.parseInt(a[0]), rounds=Integer.parseInt(a[1]);
    var mx=(com.sun.management.ThreadMXBean)java.lang.management.ManagementFactory.getThreadMXBean();
    var os=(com.sun.management.OperatingSystemMXBean)java.lang.management.ManagementFactory.getOperatingSystemMXBean();
    var pool=Executors.newFixedThreadPool(threads); var al=new ConcurrentHashMap<Long,Long>();
    for(int r=0;r<rounds;r++){ long c0=os.getProcessCpuTime(), w0=System.nanoTime(); long[][] t=new long[threads][5]; long[] s=new long[1]; long[] bytes=new long[threads]; var fs=new ArrayList<Future<?>>();
      for(int k=0;k<threads;k++){ int kk=k, rr=r; fs.add(pool.submit(()->{ try{ long b0=mx.getThreadAllocatedBytes(Thread.currentThread().threadId()); run((rr%5)*100+kk*3000,0,n,t[kk],s); bytes[kk]=mx.getThreadAllocatedBytes(Thread.currentThread().threadId())-b0; }catch(Throwable e){throw new RuntimeException(e);} return null; })); }
      for(var f:fs)try{f.get();}catch(Exception e){e.printStackTrace();System.exit(1);} double k=1e6*n*n; long w=System.nanoTime()-w0;
      System.out.printf("wall %.2f ms/chunk, cpu %.2f, alloc %.0f KiB | noiseBiomes %.2f blockBiomes %.2f density+top %.2f carve %.2f fill %.2f%n", w/k/threads,(os.getProcessCpuTime()-c0)/k/threads,bytes[0]/1024.0/n/n,t[0][0]/k,t[0][1]/k,t[0][3]/k,t[0][2]/k,t[0][4]/k); }
    pool.shutdown(); System.exit(0);
  }
}
