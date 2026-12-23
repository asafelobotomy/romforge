// The numbers above are for one system and one look (romforge writes this
// file: `filters/look.rs`); everything below is the same for all of them.
//
// Only what every reader of ReShade FX has: one pass, no ReShade.fxh.
// Rows, columns and stripes are waves averaged over the pixel they fall on
// and gone where a row has too few pixels to draw it, so a picture that isn't
// scaled by a whole number gets no uneven bands. They add as much light as
// they take away; Gain keeps the brightest of it from clipping.

texture BackBufferTex : COLOR;
sampler BackBuffer { Texture = BackBufferTex; };

static const float Pi = 3.14159265;

void ScreenVS(in uint id : SV_VertexID, out float4 pos : SV_Position, out float2 uv : TEXCOORD)
{
	uv.x = (id == 2) ? 2.0 : 0.0;
	uv.y = (id == 1) ? 2.0 : 0.0;
	pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
}

float3 decode(float3 c)
{
	return pow(max(c, 0.00001), Gamma);
}

float3 encode(float3 l)
{
	l = saturate(l);
	return lerp(1.055 * pow(max(l, 0.00001), 1.0 / 2.4) - 0.055, l * 12.92, step(l, 0.0031308));
}

// The light at `uv`, in the display's colours.
float3 light(float2 uv)
{
	float3 l = decode(saturate(tex2Dlod(BackBuffer, float4(uv, 0.0, 0.0)).rgb));
	return max(float3(dot(l, ToRed), dot(l, ToGreen), dot(l, ToBlue)), 0.0);
}

// A wave with its crest at 0, `step_` of its length to a pixel.
float3 wave(float3 x, float step_)
{
	float seen = 1.0 - smoothstep(0.34, 0.5, step_);
	return cos(2.0 * Pi * x) * sin(Pi * step_) / (Pi * step_) * seen;
}

float4 ScreenPS(float4 pos : SV_Position, float2 uv : TEXCOORD) : SV_Target
{
	// Where the picture is: centred, as large as its shape allows.
	float2 size = float2(BUFFER_WIDTH, BUFFER_HEIGHT);
	float2 picture = size;
	if (Shape > 0.0)
		picture = float2(min(size.x, size.y * Shape), min(size.y, size.x / Shape));
	float2 corner = (size - picture) * 0.5;
	// In the system's own pixels, and how many of them one pixel here is.
	float2 at = (uv * size - corner) / picture * Native;
	float2 per = Native / picture;
	float4 plain = tex2Dlod(BackBuffer, float4(uv, 0.0, 0.0));
	if (at.x < 0.0 || at.y < 0.0 || at.x > Native.x || at.y > Native.y)
		return plain;

	if (Sharp > 0.0)
	{
		// The middle of its pixel, blended over the one pixel at each edge.
		float2 cell = floor(at);
		float2 inside = at - cell;
		float2 blend = saturate((inside - 0.5) / per + 0.5 - 0.5 / per) - saturate(0.5 - 0.5 / per - (inside - 0.5) / per);
		float2 from = (cell + 0.5 + blend * 0.5) * picture / Native + corner;
		float2 middle = (cell + 0.5) * picture / Native + corner;
		float2 next = (cell + 0.5 + sign(blend)) * picture / Native + corner;
		float2 much = abs(blend) * 0.5;
		float3 a = tex2Dlod(BackBuffer, float4(middle / size, 0.0, 0.0)).rgb;
		float3 b = tex2Dlod(BackBuffer, float4(float2(next.x, middle.y) / size, 0.0, 0.0)).rgb;
		float3 c = tex2Dlod(BackBuffer, float4(float2(middle.x, next.y) / size, 0.0, 0.0)).rgb;
		float3 d = tex2Dlod(BackBuffer, float4(next / size, 0.0, 0.0)).rgb;
		return float4(lerp(lerp(a, b, much.x), lerp(c, d, much.x), much.y), plain.a);
	}

	float3 l = light(uv);
	if (Beam > 0.0)
	{
		float2 side = float2(Beam * picture.x / Native.x / size.x, 0.0);
		l = l * 0.5 + (light(uv - side) + light(uv + side)) * 0.25;
	}
	// A bright line is a wide one: less dark between it and the next.
	float bright = dot(l, float3(0.2126, 0.7152, 0.0722));
	l *= 1.0 + Rows * lerp(1.0, RowsBright, sqrt(saturate(bright))) * wave(at.yyy - 0.5, per.y);
	l *= 1.0 + Columns * wave(at.xxx - Stripes, per.x);
	int stripe = int(uv.x * size.x) % 3;
	l *= 1.0 + Mask * float3(stripe == 0 ? 2.0 : -1.0, stripe == 1 ? 2.0 : -1.0, stripe == 2 ? 2.0 : -1.0);
	return float4(encode(l * Gain), plain.a);
}

technique Romforge
{
	pass
	{
		VertexShader = ScreenVS;
		PixelShader = ScreenPS;
	}
}
