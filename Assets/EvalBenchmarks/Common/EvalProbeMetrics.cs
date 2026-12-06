using System;
using System.Collections.Generic;
using System.IO;
using UnityEngine;

namespace GameDevEval.Benchmarks
{
    [Serializable]
    public struct CustomAssertion
    {
        public string name;
        public bool passed;
        public string detail;
    }

    [Serializable]
    public class EvalProbeMetrics
    {
        public bool boot_ok = true;
        public int console_errors;
        public float avg_fps;
        public float p99_frame_ms;
        public int draw_calls;
        public long gc_alloc_bytes;
        public List<CustomAssertion> custom_assertions = new();

        public void WriteToFile(string path)
        {
            string dir = Path.GetDirectoryName(path);
            if (!string.IsNullOrEmpty(dir))
            {
                Directory.CreateDirectory(dir);
            }
            File.WriteAllText(path, JsonUtility.ToJson(this, true));
        }
    }

    public static class EvalScreenshotHelper
    {
        public static void CaptureCameraPng(Camera cam, string filePath, int width = 1280, int height = 720)
        {
            if (cam == null) return;
            string dir = Path.GetDirectoryName(filePath);
            if (!string.IsNullOrEmpty(dir)) Directory.CreateDirectory(dir);

            var rt = new RenderTexture(width, height, 24, RenderTextureFormat.ARGB32);
            var prevTarget = cam.targetTexture;
            var prevActive = RenderTexture.active;
            try
            {
                cam.targetTexture = rt;
                cam.Render();
                RenderTexture.active = rt;
                var tex = new Texture2D(width, height, TextureFormat.RGB24, false);
                tex.ReadPixels(new Rect(0, 0, width, height), 0, 0);
                tex.Apply();
                File.WriteAllBytes(filePath, tex.EncodeToPNG());
                UnityEngine.Object.Destroy(tex);
            }
            finally
            {
                cam.targetTexture = prevTarget;
                RenderTexture.active = prevActive;
                rt.Release();
                UnityEngine.Object.Destroy(rt);
            }
        }
    }
}
