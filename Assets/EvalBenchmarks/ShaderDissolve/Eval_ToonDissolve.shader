Shader "GameDevEval/Benchmarks/ToonDissolve"
{
    Properties
    {
        _BaseColor ("Base Color", Color) = (0.22, 0.58, 0.72, 1)
        _ShadeColor ("Shade Color", Color) = (0.08, 0.24, 0.36, 1)
        _EdgeColor ("Dissolve Edge Color", Color) = (1.0, 0.52, 0.14, 1)
        _Dissolve ("Dissolve Amount", Range(0, 1)) = 0.28
        _EdgeWidth ("Edge Width", Range(0.001, 0.2)) = 0.05
        _NoiseScale ("Noise Scale", Range(1, 20)) = 6.0
    }
    SubShader
    {
        Tags { "RenderType" = "Opaque" "RenderPipeline" = "UniversalPipeline" }
        Pass
        {
            Name "ForwardLit"
            Tags { "LightMode" = "UniversalForward" }
            HLSLPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Core.hlsl"
            #include "Packages/com.unity.render-pipelines.universal/ShaderLibrary/Lighting.hlsl"

            struct Attributes
            {
                float4 positionOS : POSITION;
                float3 normalOS : NORMAL;
                float2 uv : TEXCOORD0;
            };

            struct Varyings
            {
                float4 positionHCS : SV_POSITION;
                float3 normalWS : TEXCOORD0;
                float3 positionWS : TEXCOORD1;
            };

            CBUFFER_START(UnityPerMaterial)
                half4 _BaseColor;
                half4 _ShadeColor;
                half4 _EdgeColor;
                float _Dissolve;
                float _EdgeWidth;
                float _NoiseScale;
            CBUFFER_END

            float hash31(float3 p)
            {
                p = frac(p * 0.1031);
                p += dot(p, p.yzx + 33.33);
                return frac((p.x + p.y) * p.z);
            }

            float valueNoise(float3 p)
            {
                float3 i = floor(p);
                float3 f = frac(p);
                f = f * f * (3.0 - 2.0 * f);
                float n000 = hash31(i + float3(0, 0, 0));
                float n100 = hash31(i + float3(1, 0, 0));
                float n010 = hash31(i + float3(0, 1, 0));
                float n110 = hash31(i + float3(1, 1, 0));
                float n001 = hash31(i + float3(0, 0, 1));
                float n101 = hash31(i + float3(1, 0, 1));
                float n011 = hash31(i + float3(0, 1, 1));
                float n111 = hash31(i + float3(1, 1, 1));
                return lerp(
                    lerp(lerp(n000, n100, f.x), lerp(n010, n110, f.x), f.y),
                    lerp(lerp(n001, n101, f.x), lerp(n011, n111, f.x), f.y),
                    f.z
                );
            }

            Varyings vert(Attributes IN)
            {
                Varyings OUT;
                OUT.positionWS = TransformObjectToWorld(IN.positionOS.xyz);
                OUT.positionHCS = TransformWorldToHClip(OUT.positionWS);
                OUT.normalWS = TransformObjectToWorldNormal(IN.normalOS);
                return OUT;
            }

            half4 frag(Varyings IN) : SV_Target
            {
                float noise = valueNoise(IN.positionWS * _NoiseScale);
                clip(noise - _Dissolve);

                Light mainLight = GetMainLight();
                float ndotl = dot(normalize(IN.normalWS), normalize(mainLight.direction));
                half toonBand = step(0.15, ndotl);
                half3 lit = lerp(_ShadeColor.rgb, _BaseColor.rgb, toonBand);

                float edgeFactor = 1.0 - smoothstep(0.0, _EdgeWidth, noise - _Dissolve);
                half3 finalRgb = lerp(lit, _EdgeColor.rgb, edgeFactor);
                return half4(finalRgb, 1.0);
            }
            ENDHLSL
        }
    }
}
