// Put in front of every other shader.
precision highp float;
precision mediump samplerCube;

/// Everything about one planet, seen from its own centre and turned with its ground. Its radius
/// is 1 there. Matches `PlanetUniforms` in renderer.rs.
uniform vec4 u_planet[6];
#define EYE u_planet[0].xyz
#define SUN u_planet[1].xyz
#define GLOW u_planet[2]
#define CLOUD u_planet[3]
#define AIR u_planet[4]
#define CLOUD_TURNS u_planet[5]

const float CLOUD_HEIGHT = 1.045;
const float AIR_HEIGHT = 1.16;
