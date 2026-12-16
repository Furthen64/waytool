using System;
using System.Diagnostics;
using Avalonia.Controls;
using Avalonia.OpenGL;
using Avalonia.OpenGL.Controls;
using Silk.NET.OpenGL;

namespace CubeDemo;

public class CubeView : OpenGlControlBase
{
    public Action<string>? Status { get; set; }
    public Action<int>? FrameRendered { get; set; }
    private const int TargetFramesPerSecond = 60;
    private int frameNumber;
    private long nextFrameSlot;
    private bool contextReady;
    private readonly Stopwatch clock = Stopwatch.StartNew();
    private GL? api;
    private uint program, vertices;
    private int angle, aspect, faceColors, tilt;

    /// <summary>A color theme: six face colors (RGB triples) plus the viewport background.</summary>
    public sealed record CubeTheme(string Name, float[] Faces, float[] Background);

    /// <summary>The themes the demo buttons switch between. "Ocean" is the original look.</summary>
    public static readonly CubeTheme[] Themes =
    {
        new("Ocean",
            [ .12f,.68f,.85f, .20f,.80f,.72f, .88f,.52f,.15f, 1f,.72f,.24f, .38f,.48f,.92f, .55f,.41f,.85f ],
            [ .055f,.08f,.12f ]),
        new("Sunset",
            [ .95f,.36f,.24f, .98f,.58f,.20f, .99f,.78f,.32f, .86f,.26f,.44f, .62f,.22f,.55f, .99f,.64f,.44f ],
            [ .13f,.05f,.07f ]),
        new("Forest",
            [ .26f,.66f,.36f, .46f,.76f,.30f, .72f,.80f,.40f, .20f,.52f,.44f, .56f,.66f,.26f, .34f,.56f,.50f ],
            [ .04f,.10f,.06f ]),
        new("Mono",
            [ .90f,.90f,.90f, .70f,.70f,.70f, .50f,.50f,.50f, .80f,.80f,.80f, .60f,.60f,.60f, .40f,.40f,.40f ],
            [ .10f,.10f,.10f ]),
    };

    private CubeTheme theme = Themes[0];
    private double phase;          // accumulated yaw in radians (speed-scaled)
    private double lastSeconds;    // clock reading of the previous rendered frame

    /// <summary>Yaw rate multiplier: 0 freezes the cube, 1 is the original speed.</summary>
    public float Speed { get; set; } = 1f;

    /// <summary>Tilt of the rotation axis in degrees — the plane the cube spins in.
    /// 30° is the original look; 0° spins flat around the vertical axis.</summary>
    public float AxisTiltDegrees { get; set; } = 30f;

    /// <summary>The active color theme; switching it changes faces and background.
    /// (Not called "Theme" — that name is taken by Avalonia's StyledElement.)</summary>
    public CubeTheme ActiveTheme
    {
        get => theme;
        set => theme = value;
    }

    // Each group of six vertices draws one quad from the eight cube corners.
    private const string VertexBody = """
        uniform float angle, aspect, tilt;
        uniform vec3 faceColors[6];
        out vec3 color;
        const int corners[36] = int[36](
          0,1,3, 0,3,2, 4,6,7, 4,7,5,
          0,4,5, 0,5,1, 2,3,7, 2,7,6,
          0,2,6, 0,6,4, 1,5,7, 1,7,3);
        void main() {
          int id = corners[gl_VertexID];
          vec3 p = vec3(float(id & 1),float((id >> 1) & 1),float(id >> 2)) - .5;
          mat2 yaw = mat2(cos(angle),sin(angle),-sin(angle),cos(angle));
          p.xz = yaw * p.xz;
          p.yz = mat2(cos(tilt),sin(tilt),-sin(tilt),cos(tilt)) * p.yz;
          gl_Position = vec4(p.x / aspect, p.y, p.z, 1.65 + p.z * .4);
          color = faceColors[gl_VertexID / 6];
        }
        """;

    protected override void OnOpenGlInit(GlInterface gl)
    {
        api = GL.GetApi(gl.GetProcAddress);
        string header = GlVersion.Type == GlProfileType.OpenGLES
            ? "#version 300 es\nprecision highp float;\n" : "#version 150\n";
        program = api.CreateProgram();
        void Attach(ShaderType type, string body)
        {
            uint shader = api.CreateShader(type);
            api.ShaderSource(shader, header + body);
            api.CompileShader(shader);
            api.GetShader(shader, ShaderParameterName.CompileStatus, out int compiled);
            if (compiled == 0) throw new InvalidOperationException(api.GetShaderInfoLog(shader));
            api.AttachShader(program, shader);
            api.DeleteShader(shader);
        }
        Attach(ShaderType.VertexShader, VertexBody);
        Attach(ShaderType.FragmentShader, "in vec3 color; out vec4 pixel; void main(){ pixel=vec4(color,1.); }");
        api.LinkProgram(program);
        api.GetProgram(program, ProgramPropertyARB.LinkStatus, out int linked);
        if (linked == 0) throw new InvalidOperationException(api.GetProgramInfoLog(program));
        vertices = api.GenVertexArray();
        angle = api.GetUniformLocation(program, "angle");
        aspect = api.GetUniformLocation(program, "aspect");
        faceColors = api.GetUniformLocation(program, "faceColors");
        tilt = api.GetUniformLocation(program, "tilt");
        contextReady = true;
        Status?.Invoke($"{api.GetStringS(StringName.Vendor)} · {api.GetStringS(StringName.Renderer)} · OpenGL {api.GetStringS(StringName.Version)}");
    }

    protected override void OnOpenGlRender(GlInterface gl, int fb)
    {
        if (api is null || Bounds.Height <= 0 || Bounds.Width <= 0) return;
        double scale = TopLevel.GetTopLevel(this)?.RenderScaling ?? 1;
        // Integrate the yaw so changing Speed mid-flight never makes the cube jump.
        double seconds = clock.Elapsed.TotalSeconds;
        phase += (seconds - lastSeconds) * Speed;
        lastSeconds = seconds;
        api.BindFramebuffer(FramebufferTarget.Framebuffer, (uint)fb);
        api.Viewport(0, 0, (uint)Math.Round(Bounds.Width * scale), (uint)Math.Round(Bounds.Height * scale));
        api.ClearColor(theme.Background[0], theme.Background[1], theme.Background[2], 1);
        api.Enable(EnableCap.DepthTest);
        api.Clear(ClearBufferMask.ColorBufferBit | ClearBufferMask.DepthBufferBit);
        api.UseProgram(program);
        api.BindVertexArray(vertices);
        api.Uniform1(angle, (float)phase);
        api.Uniform1(aspect, (float)(Bounds.Width / Bounds.Height));
        api.Uniform1(tilt, (float)(AxisTiltDegrees * Math.PI / 180.0));
        api.Uniform3(faceColors, theme.Faces);
        api.DrawArrays(PrimitiveType.Triangles, 0, 36);
        frameNumber = frameNumber % 600 + 1;
        FrameRendered?.Invoke(frameNumber);
        nextFrameSlot = CurrentFrameSlot + 1;
        TopLevel.GetTopLevel(this)?.RequestAnimationFrame(OnAnimationFrame);
    }

    private long CurrentFrameSlot => (long)(clock.Elapsed.TotalSeconds * TargetFramesPerSecond);

    private void OnAnimationFrame(TimeSpan timestamp)
    {
        if (!contextReady) return;
        if (CurrentFrameSlot >= nextFrameSlot)
            RequestNextFrameRendering();
        else
            TopLevel.GetTopLevel(this)?.RequestAnimationFrame(OnAnimationFrame);
    }

    protected override void OnOpenGlDeinit(GlInterface gl)
    {
        contextReady = false;
        api?.DeleteVertexArray(vertices);
        api?.DeleteProgram(program);
        api?.Dispose();
        api = null;
    }
}
