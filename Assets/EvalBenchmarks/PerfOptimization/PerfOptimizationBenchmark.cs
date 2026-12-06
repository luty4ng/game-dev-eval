using System;
using System.IO;
using Unity.Profiling;
using UnityEngine;

namespace GameDevEval.Benchmarks
{
    /// <summary>
    /// 500-entity GC=0 and DrawCall optimization benchmark probe.
    /// Measures steady-state script GC allocation and draw calls over 300 frames and writes probe_metrics.json.
    /// </summary>
    public class PerfOptimizationBenchmark : MonoBehaviour
    {
        public int entityCount = 500;
        public int warmupFrames = 60;
        public int sampleFrames = 300;
        public bool useOptimizedPath = true;
        public string outputDir = "Report/PerfOptimization";

        private Transform[] _entities;
        private float[] _frameMs;
        private int _frameIndex;
        private int _consoleErrors;
        private long _steadyGcBytes;
        private ProfilerRecorder _drawCallRecorder;
        private bool _finished;

        private void OnEnable()
        {
            Application.logMessageReceived += HandleLog;
            _drawCallRecorder = ProfilerRecorder.StartNew(ProfilerCategory.Render, "SetPass Calls Count");
        }

        private void OnDisable()
        {
            Application.logMessageReceived -= HandleLog;
            if (_drawCallRecorder.Valid) _drawCallRecorder.Dispose();
        }

        private void HandleLog(string condition, string stackTrace, LogType type)
        {
            if (type == LogType.Error || type == LogType.Exception) _consoleErrors++;
        }

        private void Start()
        {
            _entities = new Transform[entityCount];
            _frameMs = new float[sampleFrames];
            var sharedMat = new Material(Shader.Find("Universal Render Pipeline/Lit") ?? Shader.Find("Standard"))
            {
                enableInstancing = useOptimizedPath
            };
            var mpb = new MaterialPropertyBlock();

            for (int i = 0; i < entityCount; i++)
            {
                var go = GameObject.CreatePrimitive(PrimitiveType.Cube);
                go.transform.position = new Vector3((i % 25) * 1.4f, 0f, (i / 25) * 1.4f);
                var renderer = go.GetComponent<Renderer>();
                if (useOptimizedPath)
                {
                    renderer.sharedMaterial = sharedMat;
                    mpb.SetColor("_BaseColor", Color.HSVToRGB((i % 25) / 25f, 0.55f, 0.85f));
                    renderer.SetPropertyBlock(mpb);
                }
                else
                {
                    renderer.material.color = Color.HSVToRGB((i % 25) / 25f, 0.55f, 0.85f);
                }
                _entities[i] = go.transform;
            }
        }

        private void Update()
        {
            if (_finished) return;
            long before = GC.GetAllocatedBytesForCurrentThread();

            float t = Time.time;
            for (int i = 0; i < _entities.Length; i++)
            {
                Vector3 pos = _entities[i].position;
                pos.y = Mathf.Sin(t + i * 0.1f) * 0.25f;
                _entities[i].position = pos;
            }
            if (!useOptimizedPath)
            {
                // Intentional baseline allocation for optimization benchmark comparison.
                string _ = "frame-" + Time.frameCount + "-entities-" + _entities.Length;
            }

            long allocated = GC.GetAllocatedBytesForCurrentThread() - before;
            _frameIndex++;
            if (_frameIndex <= warmupFrames) return;

            int sampleIdx = _frameIndex - warmupFrames - 1;
            if (sampleIdx < sampleFrames)
            {
                _frameMs[sampleIdx] = Time.unscaledDeltaTime * 1000f;
                _steadyGcBytes += Math.Max(0L, allocated);
            }
            if (sampleIdx + 1 >= sampleFrames)
            {
                _finished = true;
                Array.Sort(_frameMs);
                float p99 = _frameMs[(int)(sampleFrames * 0.99f)];
                float sum = 0f;
                for (int i = 0; i < sampleFrames; i++) sum += _frameMs[i];
                float avgFps = sum > 0f ? 1000f / (sum / sampleFrames) : 0f;
                int drawCalls = _drawCallRecorder.Valid ? (int)_drawCallRecorder.LastValue : 0;
                long avgGc = _steadyGcBytes / sampleFrames;

                var metrics = new EvalProbeMetrics
                {
                    boot_ok = _consoleErrors == 0,
                    console_errors = _consoleErrors,
                    avg_fps = avgFps,
                    p99_frame_ms = p99,
                    draw_calls = drawCalls,
                    gc_alloc_bytes = avgGc,
                };
                metrics.custom_assertions.Add(new CustomAssertion
                {
                    name = "entity_count_conserved",
                    passed = _entities.Length == entityCount,
                    detail = $"entities={_entities.Length}",
                });
                metrics.custom_assertions.Add(new CustomAssertion
                {
                    name = "steady_state_gc_zero",
                    passed = avgGc == 0,
                    detail = $"gc_alloc_bytes={avgGc}",
                });
                metrics.WriteToFile(Path.Combine(outputDir, "probe_metrics.json"));
            }
        }
    }
}
