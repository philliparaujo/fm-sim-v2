// Three.js scene for watching the sim.
//
// The camera is renderer-only state: it reads interpolated snapshots and never
// feeds anything back into the sim. Sim coordinates (x, y, z = height) map to
// Three.js as (x, z, y): Three is y-up, and the turf is the XZ plane.
//
// Cameras: All-22 (the whole field from above, offense attacking right), a
// high sideline broadcast camera, and a game camera behind the offense,
// zoomed in, the offense attacking up the screen. The moving cameras ease
// after the ball and jump to the new spot between plays.
//
// Layers: field (the home team's end zones and midfield, `setHome`), goal
// posts, the line of scrimmage and line to gain (always on), debug
// overlays drawn from the play's diagram (routes, zones, man matchups, run
// path, the pass's aim point and flight; toggleable), then players and the
// ball. Rings at a player's feet show who has the ball, who is blocked or
// stunned, who is tracking a pass, and whom the QB is reading.
//
// Players are pucks about as wide as the player (from his weight), in his
// team's uniform with any pattern round the body (`setTeamKits`), kept short
// so the field reads at a glance. The sim sends each body's facing and pose
// (see sim/src/body.rs), and the puck tips with it: a lean when running, into
// a block, a hit or a truck, toward the tackler as he plants for a juke and
// into the cut after it, low on a dive; off the turf over a hurdle. A player
// on the ground tips over the way he fell and turns darker until he's up.
// Callouts (floating words for a move that worked, a big hit or a fumble)
// are toggleable.

import * as THREE from "three";
import { H, P, type PlayEvent, type PlayInfo, type PlayLog, type Pose, type SimMeta, type Vec2 } from "../lib/sim";
import { kitCanvas, type Kit } from "../lib/kit";
import { paintField, type FieldBrand } from "./fieldTexture";

export type CameraMode = "all22" | "broadcast" | "game";

/** Team 0 and team 1 (the score bug uses the same pair). */
export const TEAM_COLORS = ["#2f7de1", "#e04a3c"] as const;
const ROUTE_COLOR = "#cfe3ff";
const ZONE_COLOR = "#ff9a8a";
const RUN_COLOR = "#ffd23f";
const ARC_COLOR = "#ffffff";
const LOS_COLOR = "#4aa3ff";
const FIRST_DOWN_COLOR = "#f2d14b";
/** Facing turn rate (radians per sim second) and how long a fall takes to hit the turf. */
const TURN_RATE = 14;
const TOPPLE_SECONDS = 0.35;
/** Puck height (yards), and how far a downed player's puck tips over (radians). */
const PUCK_HEIGHT = 0.45;
const DOWN_TILT = 0.55;
const GET_UP_RATE = 5;
/** The real ball is ~0.3 yd long; drawn larger so it reads from the All-22 view. */
const BALL_SCALE = 2.2;
/** Game camera: how far behind and above the point it looks at, how far
 * past the ball that point is, and how much it follows the ball across. */
const GAME_CAM = { back: 19, up: 15, ahead: 4, follow: 0.75, fov: 46 };
/** Broadcast camera: height, distance past the far sideline, lens (framed
 * for real-size players: about 50 yards across at the ball). */
const BROADCAST_CAM = { up: 28, back: 32, fov: 22 };
/** Heights (yards) that keep flat overlays stacked above the turf without z-fighting. */
const LAYER = { lines: 0.02, zones: 0.03, routes: 0.04, rings: 0.05 };

export class FieldScene {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly all22: THREE.OrthographicCamera;
  private readonly broadcast: THREE.PerspectiveCamera;
  private readonly game: THREE.PerspectiveCamera;
  private readonly gameLook = new THREE.Vector3();
  /** The moving cameras jump rather than ease on their next frame. */
  private cut = true;
  private readonly tokens: Token[] = [];
  private readonly ball: THREE.Mesh;
  private readonly shadow: THREE.Mesh<THREE.CircleGeometry, THREE.MeshBasicMaterial>;
  private readonly losLine: THREE.Mesh;
  private readonly firstDownLine: THREE.Mesh;
  private readonly overlay = new THREE.Group();
  private readonly manLines: THREE.LineSegments;
  private readonly throwMarker: THREE.Mesh<THREE.RingGeometry, THREE.MeshBasicMaterial>;
  private readonly arc: THREE.Line<THREE.BufferGeometry, THREE.LineDashedMaterial>;
  private arcTick = -1;
  /** Floating word over a duel or fumble ("JUKE", "BIG HIT", "FUMBLE"). */
  private readonly callout = new THREE.Sprite();
  private calloutTick = -1;
  private calloutPlayer = 0;
  private calloutAge = Infinity;
  private callouts = true;
  /** The ball carrier's name, under him on screen. */
  private readonly nameplate = new THREE.Sprite();
  private names: (string | undefined)[] = [];
  private readonly screenUp = new THREE.Vector3();
  private readonly lookAt = new THREE.Vector3();
  private man: [number, number][] = [];
  private mode: CameraMode = "all22";
  private aspect = 1;
  private readonly turf: THREE.Mesh<THREE.PlaneGeometry, THREE.MeshLambertMaterial>;

  /** This scene's label textures (each renderer keeps its own, freed with it). */
  private readonly labels = new Labels();

  constructor(
    canvas: HTMLCanvasElement,
    private readonly meta: SimMeta,
  ) {
    const { field } = meta;
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.scene.background = new THREE.Color("#0b0f0c");

    this.scene.add(new THREE.AmbientLight("#ffffff", 1.6));
    const sun = new THREE.DirectionalLight("#ffffff", 1.4);
    sun.position.set(30, 80, 70);
    this.scene.add(sun);

    // Apron around the field, then the painted field itself.
    const apron = new THREE.Mesh(
      new THREE.PlaneGeometry(field.length + 24, field.width + 24),
      new THREE.MeshLambertMaterial({ color: "#20482a" }),
    );
    apron.rotation.x = -Math.PI / 2;
    apron.position.set(field.length / 2, -0.02, field.width / 2);
    this.scene.add(apron);

    const turf = new THREE.Mesh(
      new THREE.PlaneGeometry(field.length, field.width),
      new THREE.MeshLambertMaterial({ map: this.fieldTexture(null) }),
    );
    // Rotating -90° about X maps texture-down (canvas +y) to world +z, i.e. sim +y.
    turf.rotation.x = -Math.PI / 2;
    turf.position.set(field.length / 2, 0, field.width / 2);
    this.scene.add(turf);
    this.turf = turf;
    for (const x of [0, field.length]) this.scene.add(goalPost(x, field.width / 2, x === 0 ? -1 : 1));

    this.losLine = fieldLine(field.width, LOS_COLOR);
    this.firstDownLine = fieldLine(field.width, FIRST_DOWN_COLOR);
    this.scene.add(this.losLine, this.firstDownLine);

    this.scene.add(this.overlay);
    this.callout.scale.set(6, 3, 1);
    this.callout.visible = false;
    this.scene.add(this.callout);
    this.nameplate.scale.set(...NAMEPLATE_SIZE, 1);
    this.nameplate.renderOrder = 11;
    this.nameplate.visible = false;
    this.scene.add(this.nameplate);
    this.manLines = new THREE.LineSegments(
      new THREE.BufferGeometry(),
      new THREE.LineBasicMaterial({ color: ZONE_COLOR, transparent: true, opacity: 0.7 }),
    );
    this.scene.add(this.manLines);
    this.throwMarker = new THREE.Mesh(
      new THREE.RingGeometry(0.5, 0.75, 24),
      new THREE.MeshBasicMaterial({ color: "#ffffff", transparent: true, opacity: 0.85 }),
    );
    this.throwMarker.rotation.x = -Math.PI / 2;
    this.throwMarker.visible = false;
    this.scene.add(this.throwMarker);
    this.arc = new THREE.Line(
      new THREE.BufferGeometry(),
      new THREE.LineDashedMaterial({
        color: ARC_COLOR,
        transparent: true,
        opacity: 0.6,
        dashSize: 0.6,
        gapSize: 0.4,
      }),
    );
    this.arc.visible = false;
    this.scene.add(this.arc);

    for (let i = 0; i < 22; i++) {
      this.tokens.push(new Token(i < 11 ? 0 : 1, this.labels));
      this.scene.add(this.tokens[i].group);
    }

    this.ball = new THREE.Mesh(
      new THREE.SphereGeometry(0.075 * BALL_SCALE, 16, 12),
      new THREE.MeshLambertMaterial({ color: "#8a4a1f" }),
    );
    this.ball.scale.set(1.7, 1, 1); // prolate: long axis along local x
    this.scene.add(this.ball);

    this.shadow = new THREE.Mesh(
      new THREE.CircleGeometry(0.22 * BALL_SCALE, 20),
      new THREE.MeshBasicMaterial({ color: "#000000", transparent: true, opacity: 0.35 }),
    );
    this.shadow.rotation.x = -Math.PI / 2;
    this.scene.add(this.shadow);

    this.all22 = new THREE.OrthographicCamera();
    this.all22.position.set(field.length / 2, 100, field.width / 2);
    this.all22.up.set(0, 0, -1); // screen-up = sim −y, so y = 0 is the top sideline
    this.all22.lookAt(field.length / 2, 0, field.width / 2);

    this.broadcast = new THREE.PerspectiveCamera(BROADCAST_CAM.fov, 1, 0.5, 500);
    this.lookAt.set(field.length / 2, 0, field.width / 2);
    this.game = new THREE.PerspectiveCamera(GAME_CAM.fov, 1, 0.5, 500);
    this.setTeamKits(TEAM_COLORS.map((color) => ({ color, trim: color, pattern: "solid" as const })));
  }

  private fieldTexture(brand: FieldBrand | null): THREE.CanvasTexture {
    const texture = new THREE.CanvasTexture(paintField(this.meta.field, brand));
    texture.colorSpace = THREE.SRGBColorSpace;
    texture.anisotropy = this.renderer.capabilities.getMaxAnisotropy();
    return texture;
  }

  /** Paints the home team's end zones and midfield logo (`null`: plain). */
  setHome(brand: FieldBrand | null) {
    const old = this.turf.material.map;
    this.turf.material.map = this.fieldTexture(brand);
    this.turf.material.needsUpdate = true;
    old?.dispose();
  }

  /** What team 0 and team 1 wear (a league game's teams). */
  setTeamKits(kits: readonly Kit[]) {
    kits.forEach((kit, t) => {
      const texture = new THREE.CanvasTexture(kitCanvas(kit));
      texture.colorSpace = THREE.SRGBColorSpace;
      texture.anisotropy = this.renderer.capabilities.getMaxAnisotropy();
      TEAM[t][0].map?.dispose();
      for (const [[side, top], shade] of [
        [TEAM[t], 1],
        [TEAM_DOWN[t], 0.5],
      ] as const) {
        top.color.set(kit.color).multiplyScalar(shade);
        side.color.set("#ffffff").multiplyScalar(shade);
        side.map = texture;
        side.needsUpdate = true;
      }
    });
  }

  setMode(mode: CameraMode) {
    this.mode = mode;
    this.cut = true;
  }

  setCallouts(on: boolean) {
    this.callouts = on;
  }

  setOverlays(on: boolean) {
    this.overlay.visible = on;
    this.manLines.visible = on;
    this.throwMarker.material.opacity = on ? 0.85 : 0;
    this.arc.material.opacity = on ? 0.6 : 0;
  }

  /** A new play: relabel tokens, move the lines, redraw the play's diagram. */
  setPlay(info: PlayInfo) {
    info.players.forEach((p, i) => this.tokens[i]?.setPlayer(p.label, p.mass, p.team, p.color));
    this.names = info.players.map((p) => p.name);
    this.losLine.position.x = info.los_x;
    this.firstDownLine.position.x = info.first_down_x;
    this.firstDownLine.visible = info.first_down_x < this.meta.field.length - this.meta.field.endzone;
    this.throwMarker.visible = false;
    this.arc.visible = false;
    this.arcTick = -1;
    this.cut = true;

    clearGroup(this.overlay);
    const d = info.diagram;
    const routeMaterial = new THREE.MeshBasicMaterial({ color: ROUTE_COLOR, transparent: true, opacity: 0.55 });
    for (const r of d.routes) {
      this.overlay.add(ribbon(r.points, 0.22, routeMaterial, LAYER.routes));
      this.overlay.add(dot(r.points[r.points.length - 1], 0.35, routeMaterial, LAYER.routes));
    }
    const zoneMaterial = new THREE.MeshBasicMaterial({ color: ZONE_COLOR, transparent: true, opacity: 0.35 });
    for (const z of d.zones) {
      const ring = new THREE.Mesh(new THREE.RingGeometry(z.radius - 0.2, z.radius, 48), zoneMaterial);
      ring.rotation.x = -Math.PI / 2;
      ring.position.set(z.spot.x, LAYER.zones, z.spot.y);
      this.overlay.add(ring, dot(z.spot, 0.4, zoneMaterial, LAYER.zones));
    }
    if (d.run) {
      const runMaterial = new THREE.MeshBasicMaterial({ color: RUN_COLOR, transparent: true, opacity: 0.6 });
      this.overlay.add(ribbon([d.run.mesh, d.run.aim], 0.3, runMaterial, LAYER.routes));
      this.overlay.add(dot(d.run.aim, 0.45, runMaterial, LAYER.routes));
    }
    this.man = d.man;
    this.manLines.geometry.setAttribute(
      "position",
      new THREE.BufferAttribute(new Float32Array(this.man.length * 6), 3),
    );
  }

  /** Events so far on the current play (marks where a pass is aimed and its flight). */
  setLog(log: PlayLog) {
    const shown = [...log.events].reverse().find((e) => e.type === "Duel" || e.type === "Fumble");
    if (shown && shown.tick !== this.calloutTick) {
      this.calloutTick = shown.tick;
      const word = calloutWord(shown);
      if (word) {
        this.callout.material = this.labels.callout(word);
        this.calloutPlayer = Number(shown.carrier);
        this.calloutAge = 0;
      }
    }
    const thrown = [...log.events].reverse().find((e) => e.type === "Throw");
    if (thrown && thrown.tick !== this.arcTick) {
      this.arcTick = thrown.tick;
      this.throwMarker.position.set(Number(thrown.x), LAYER.rings, Number(thrown.y));
      this.throwMarker.visible = true;
      this.arc.geometry.dispose();
      this.arc.geometry = new THREE.BufferGeometry().setFromPoints(flight(thrown, this.meta.gravity));
      this.arc.computeLineDistances();
      this.arc.visible = true;
    }
  }

  resize(width: number, height: number) {
    this.renderer.setSize(width, height, false);
    this.aspect = width / Math.max(height, 1);
    const { field } = this.meta;
    const margin = 3;
    const viewW = Math.max(field.length + margin * 2, (field.width + margin * 2) * this.aspect);
    const viewH = viewW / this.aspect;
    Object.assign(this.all22, {
      left: -viewW / 2,
      right: viewW / 2,
      top: viewH / 2,
      bottom: -viewH / 2,
      near: 1,
      far: 200,
    });
    this.all22.updateProjectionMatrix();
    this.broadcast.aspect = this.aspect;
    this.broadcast.updateProjectionMatrix();
    this.game.aspect = this.aspect;
    this.game.updateProjectionMatrix();
  }

  /**
   * Draws the state between two consecutive snapshots: `alpha` 0 → `prev`, 1 → `curr`.
   * `frameSeconds` is real time since the last frame (for camera smoothing);
   * `simSeconds` is sim time since the last frame (for body animation).
   */
  update(prev: Float32Array, curr: Float32Array, alpha: number, frameSeconds: number, simSeconds: number) {
    const { header, stride } = this.meta.layout;
    const { flags } = this.meta;
    // Players are re-spotted between plays: don't slide them across the field.
    const newPlay = prev[H.playIndex] !== curr[H.playIndex];
    if (newPlay) alpha = 1;
    const lerp = (i: number) => prev[i] + (curr[i] - prev[i]) * alpha;

    const count = Math.min(curr[H.players], this.tokens.length);
    let carrier = -1;
    for (let p = 0; p < count; p++) {
      const o = header + p * stride;
      if (curr[o + P.flags] & flags.carrier) carrier = p;
      const code = curr[o + P.pose];
      const samePose = prev[o + P.pose] === code;
      this.tokens[p].place(
        {
          x: lerp(o + P.x),
          y: lerp(o + P.y),
          z: lerp(o + P.z),
          speed: Math.hypot(lerp(o + P.vx), lerp(o + P.vy)),
          facing: lerpAngle(prev[o + P.facing], curr[o + P.facing], alpha),
          pose: this.meta.poses[code] ?? "stand",
          t: samePose ? lerp(o + P.poseT) : curr[o + P.poseT],
          dir: samePose ? lerpAngle(prev[o + P.poseDir], curr[o + P.poseDir], alpha) : curr[o + P.poseDir],
          flags: curr[o + P.flags],
        },
        flags,
        newPlay ? Infinity : simSeconds,
      );
    }

    const pos = this.manLines.geometry.getAttribute("position") as THREE.BufferAttribute | undefined;
    if (pos && this.manLines.visible) {
      this.man.forEach(([d, r], k) => {
        const a = this.tokens[d].group.position;
        const b = this.tokens[r].group.position;
        pos.setXYZ(k * 2, a.x, LAYER.rings, a.z);
        pos.setXYZ(k * 2 + 1, b.x, LAYER.rings, b.z);
      });
      pos.needsUpdate = true;
    }

    const [bx, by, bz] = [lerp(H.ballX), lerp(H.ballY), lerp(H.ballZ)];
    this.ball.position.set(bx, bz, by);
    const vx = curr[H.ballX] - prev[H.ballX];
    const vy = curr[H.ballY] - prev[H.ballY];
    if (vx * vx + vy * vy > 1e-6) this.ball.rotation.y = -Math.atan2(vy, vx);
    this.shadow.position.set(bx, 0.03, by);
    this.shadow.scale.setScalar(1 + bz * 0.12);
    this.shadow.material.opacity = 0.35 / (1 + bz * 0.25);

    const name = carrier >= 0 ? this.names[carrier] : undefined;
    this.nameplate.visible = name !== undefined;
    if (name !== undefined) {
      this.nameplate.material = this.labels.name(name);
      // Under him on screen, whichever camera: down the screen's vertical.
      const camera = { all22: this.all22, broadcast: this.broadcast, game: this.game }[this.mode];
      this.screenUp.setFromMatrixColumn(camera.matrixWorld, 1).normalize();
      const at = this.tokens[carrier].group.position;
      this.nameplate.position.set(at.x, 0, at.z).addScaledVector(this.screenUp, -NAMEPLATE_DROP);
    }

    this.calloutAge += frameSeconds;
    const token = this.tokens[this.calloutPlayer];
    this.callout.visible = this.callouts && this.calloutAge < CALLOUT_SECONDS && token !== undefined;
    if (this.callout.visible && token) {
      const rise = this.calloutAge * 1.5;
      this.callout.position.set(token.group.position.x, token.height + 1.6 + rise, token.group.position.z);
      this.callout.material.opacity = 1 - this.calloutAge / CALLOUT_SECONDS;
    }

    if (this.mode === "broadcast") this.directBroadcast(bx, by, frameSeconds);
    if (this.mode === "game") this.directGame(bx, by, frameSeconds);
    this.cut = false;
  }

  render() {
    const camera = { all22: this.all22, broadcast: this.broadcast, game: this.game }[this.mode];
    this.renderer.render(this.scene, camera);
  }

  dispose() {
    clearGroup(this.overlay);
    this.labels.dispose();
    this.renderer.dispose();
    // Let the browser have the context back now, not when it's collected:
    // it only allows a few at a time.
    this.renderer.forceContextLoss();
  }

  /** Placeholder camera director: a high sideline camera that eases after the ball. */
  private directBroadcast(ballX: number, ballY: number, frameSeconds: number) {
    const { field } = this.meta;
    const ease = this.cut ? 1 : 1 - Math.exp(-frameSeconds * 2.5);
    const goalX = ballX + 6; // lead slightly toward the direction of attack
    const goalZ = (ballY + field.width / 2) / 2;
    this.lookAt.x += (goalX - this.lookAt.x) * ease;
    this.lookAt.z += (goalZ - this.lookAt.z) * ease;
    this.broadcast.position.set(this.lookAt.x, BROADCAST_CAM.up, field.width + BROADCAST_CAM.back);
    this.broadcast.lookAt(this.lookAt);
  }

  /**
   * Game camera: behind the offense (sim −x), looking up the field, so the
   * offense attacks up the screen with its left on the left.
   */
  private directGame(ballX: number, ballY: number, frameSeconds: number) {
    const { field } = this.meta;
    const ease = this.cut ? 1 : 1 - Math.exp(-frameSeconds * 3);
    const middle = field.width / 2;
    const goalX = ballX + GAME_CAM.ahead;
    const goalZ = middle + (ballY - middle) * GAME_CAM.follow;
    this.gameLook.x += (goalX - this.gameLook.x) * ease;
    this.gameLook.z += (goalZ - this.gameLook.z) * ease;
    this.game.position.set(this.gameLook.x - GAME_CAM.back, GAME_CAM.up, this.gameLook.z);
    this.game.lookAt(this.gameLook);
  }
}

const RING_COLORS = {
  carrier: "#ffd23f",
  engaged: "#ffffff",
  stunned: "#7d8a80",
  tracking: "#5fe3d0",
  read: "#b98cff",
};

/** One player's state for a frame, interpolated from the snapshots. */
type BodyFrame = {
  x: number;
  y: number;
  /** Feet off the turf (yards). */
  z: number;
  speed: number;
  /** Radians, sim frame. */
  facing: number;
  pose: Pose;
  t: number;
  dir: number;
  flags: number;
};

/** How the cylinder is tipped this frame: forward (`pitch`), to his left (`roll`), squatting (`crouch`, 0–1). */
type Tilt = { pitch: number; roll: number; crouch: number };

const bodyGeometry = (() => {
  const g = new THREE.CylinderGeometry(1, 1, 1, 24);
  g.translate(0, 0.5, 0);
  return g;
})();
const ringGeometry = new THREE.RingGeometry(0.5, 0.68, 28);
/** A puck's materials: his side (the uniform, with its pattern), his plain top and his underside. */
const puck = () => {
  const [side, top] = [new THREE.MeshLambertMaterial(), new THREE.MeshLambertMaterial()];
  return [side, top, top] as [THREE.MeshLambertMaterial, THREE.MeshLambertMaterial, THREE.MeshLambertMaterial];
};
const TEAM = TEAM_COLORS.map(puck);
/** A player on the ground: his uniform, darker. */
const TEAM_DOWN = TEAM_COLORS.map(puck);

/**
 * One player: a puck about his width, a role label, and a ring showing his
 * state. `group` sits at his feet; `yaw` turns him to face; `body` tips about
 * his feet (leans, falls). In `yaw`'s frame +x is ahead and +z to his left.
 */
class Token {
  readonly group = new THREE.Group();
  readonly height = PUCK_HEIGHT;
  /** Which team (0 or 1) he plays for this play. */
  private team: number;
  private readonly yaw = new THREE.Group();
  private readonly body: THREE.Mesh;
  private readonly label: THREE.Sprite;
  private readonly ring: THREE.Mesh<THREE.RingGeometry, THREE.MeshBasicMaterial>;
  /** Smoothed facing (sim radians), and how far over he is (0 up, 1 flat). */
  private heading = 0;
  private over = 0;
  /** The fall he's in: which way he's going down (sim radians), forward (+1) or backward (−1). */
  private fall: { yaw: number; sign: number } | null = null;

  constructor(
    team: number,
    private readonly labels: Labels,
  ) {
    this.team = team;
    this.ring = new THREE.Mesh(ringGeometry, new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.9 }));
    this.ring.rotation.x = -Math.PI / 2;
    this.ring.visible = false;
    this.body = new THREE.Mesh(bodyGeometry, TEAM[team]);
    this.yaw.add(this.body);
    this.label = new THREE.Sprite(labels.label("?"));
    this.label.scale.set(1.6, 0.8, 1);
    this.label.renderOrder = 10;
    this.group.add(this.ring, this.yaw, this.label);
    this.setPlayer("?", 220, team);
  }

  /** Who he is this play: his label (and its color), weight (pounds) and team. */
  setPlayer(label: string, mass: number, team: number, color = "#ffffff") {
    this.team = team;
    this.body.material = TEAM[team];
    this.label.material = this.labels.label(label, color);
    // About 18 inches across for a 200 lb player, 22 for a lineman.
    const radius = Math.min(0.32, Math.max(0.24, 0.25 + (mass - 200) * 0.0006));
    this.body.scale.set(radius, PUCK_HEIGHT, radius);
    this.label.position.y = PUCK_HEIGHT + 0.6;
  }

  /** `seconds`: sim time since the last frame (`Infinity` snaps him into place). */
  place(f: BodyFrame, flags: SimMeta["flags"], seconds: number) {
    const dt = Math.min(seconds, 0.25);
    const snap = !Number.isFinite(seconds);
    this.group.position.set(f.x, f.z, f.y);
    // His state ring stays on the turf when he leaves it.
    this.ring.position.y = LAYER.rings - f.z;
    const order = ["carrier", "engaged", "stunned", "tracking", "read"] as const;
    const state = order.find((k) => f.flags & flags[k]) ?? null;
    this.ring.visible = state !== null;
    if (state) this.ring.material.color.set(RING_COLORS[state]);

    // Facing: turn toward the sim's, at a human rate.
    if (snap) this.heading = f.facing;
    else this.heading += clampAngle(wrapAngle(f.facing - this.heading), TURN_RATE * dt);

    // Falls: he topples the way he's going down, and gets back up after.
    if (f.pose === "fall") {
      if (!this.fall) {
        const forward = Math.cos(f.dir - this.heading) >= 0;
        this.fall = { yaw: forward ? f.dir : f.dir + Math.PI, sign: forward ? 1 : -1 };
      }
      this.over = snap ? 1 : Math.min(1, Math.max(this.over, f.t / TOPPLE_SECONDS));
    } else {
      this.over = snap ? 0 : Math.max(0, this.over - GET_UP_RATE * dt);
      if (this.over === 0) this.fall = null;
    }

    let tilt: Tilt;
    if (this.fall) {
      this.heading = this.fall.yaw;
      tilt = { pitch: DOWN_TILT * easeOut(this.over) * this.fall.sign, roll: 0, crouch: 0 };
    } else {
      tilt = this.tilt(f);
    }
    this.body.material = (f.pose === "fall" ? TEAM_DOWN : TEAM)[this.team];
    this.yaw.rotation.y = -this.heading;
    this.body.rotation.set(tilt.roll, 0, -tilt.pitch, "XYZ");
    this.body.scale.y = PUCK_HEIGHT * (1 - 0.2 * tilt.crouch);
  }

  /** How a pose tips him. */
  private tilt(f: BodyFrame): Tilt {
    const s: Tilt = { pitch: 0.12 * Math.min(f.speed / 9, 1), roll: 0, crouch: 0 };
    // Which side of him the pose's direction is on (+1 his left).
    const side = Math.sin(wrapAngle(f.dir - this.heading)) >= 0 ? 1 : -1;
    const t = Math.min(Math.max(f.t, 0), 1);
    const arc = Math.sin(Math.PI * t);
    switch (f.pose) {
      case "block":
        s.pitch = 0.25;
        s.crouch = 0.3;
        break;
      case "setJuke":
        // Plants and sells it toward the tackler...
        s.roll = side * 0.3 * t;
        s.crouch = 0.25 * t;
        break;
      case "juke":
        // ...then leans hard into the cut the other way.
        s.roll = side * 0.45 * arc;
        s.crouch = 0.25 * arc;
        break;
      case "spin":
        s.crouch = 0.25;
        break;
      case "setStiffArm":
      case "stiffArm":
        s.roll = -side * 0.2;
        break;
      case "setTruck":
        s.pitch = 0.2 + 0.3 * t;
        s.crouch = 0.25 * t;
        break;
      case "truck":
        s.pitch = 0.5 - 0.25 * t;
        s.crouch = 0.25;
        break;
      case "hurdle":
        s.pitch = 0.3 * arc;
        break;
      case "lunge":
        s.pitch = 0.25 + 0.6 * Math.sin(Math.PI * Math.min(t * 1.4, 1));
        break;
      case "bigHit":
        s.pitch = 0.45;
        s.crouch = 0.3;
        break;
      case "breakDown":
        s.pitch = 0.15;
        s.crouch = 0.45 * t;
        break;
      case "dive":
        s.pitch = 0.3 + 1.0 * t;
        break;
      case "wrap":
        s.pitch = 0.4;
        s.crouch = 0.25;
        break;
      case "held":
        s.pitch = 0.3;
        s.crouch = 0.2;
        break;
      default:
        break;
    }
    return s;
  }
}

function wrapAngle(a: number): number {
  return a - Math.PI * 2 * Math.round(a / (Math.PI * 2));
}

function clampAngle(a: number, max: number): number {
  return Math.max(-max, Math.min(max, a));
}

function lerpAngle(a: number, b: number, alpha: number): number {
  return a + wrapAngle(b - a) * alpha;
}

function easeOut(t: number): number {
  return 1 - (1 - t) * (1 - t);
}

/** Points along a pass's flight from its release until it lands or passes its aim point. */
function flight(e: PlayEvent, gravity: number): THREE.Vector3[] {
  const [ox, oy, oz] = [Number(e.ox), Number(e.oy), Number(e.oz)];
  const [vx, vy, vz] = [Number(e.vx), Number(e.vy), Number(e.vz)];
  const along = Math.hypot(vx, vy) || 1;
  const reach = Math.hypot(Number(e.x) - ox, Number(e.y) - oy) / along;
  const points: THREE.Vector3[] = [];
  for (let t = 0; t <= reach * 1.1 + 1e-6; t += 1 / 30) {
    const z = oz + vz * t - 0.5 * gravity * t * t;
    if (z < 0) break;
    points.push(new THREE.Vector3(ox + vx * t, z, oy + vy * t));
  }
  return points;
}

/** A thin line across the field at x = 0 (move it with `position.x`). */
function fieldLine(width: number, color: string): THREE.Mesh {
  const line = new THREE.Mesh(
    new THREE.PlaneGeometry(0.25, width),
    new THREE.MeshBasicMaterial({ color, transparent: true, opacity: 0.8 }),
  );
  line.rotation.x = -Math.PI / 2;
  line.position.set(0, LAYER.lines, width / 2);
  return line;
}

/** A flat strip of constant width along a polyline on the turf. */
function ribbon(points: Vec2[], width: number, material: THREE.Material, height: number): THREE.Mesh {
  const half = width / 2;
  const vertices: number[] = [];
  const index: number[] = [];
  points.forEach((p, k) => {
    const a = points[Math.max(k - 1, 0)];
    const b = points[Math.min(k + 1, points.length - 1)];
    let nx = -(b.y - a.y);
    let ny = b.x - a.x;
    const len = Math.hypot(nx, ny) || 1;
    nx = (nx / len) * half;
    ny = (ny / len) * half;
    vertices.push(p.x + nx, height, p.y + ny, p.x - nx, height, p.y - ny);
    if (k > 0) {
      const i = k * 2;
      index.push(i - 2, i - 1, i, i - 1, i + 1, i);
    }
  });
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute("position", new THREE.Float32BufferAttribute(vertices, 3));
  geometry.setIndex(index);
  const mesh = new THREE.Mesh(geometry, material);
  material.side = THREE.DoubleSide;
  return mesh;
}

function dot(at: Vec2, radius: number, material: THREE.Material, height: number): THREE.Mesh {
  const mesh = new THREE.Mesh(new THREE.CircleGeometry(radius, 16), material);
  mesh.rotation.x = -Math.PI / 2;
  mesh.position.set(at.x, height, at.y);
  return mesh;
}

function clearGroup(group: THREE.Group) {
  for (const child of [...group.children]) {
    group.remove(child);
    if (child instanceof THREE.Mesh) child.geometry.dispose();
  }
}

/** How long a duel callout floats (real seconds). */
const CALLOUT_SECONDS = 1.2;

/** The word for a duel that's worth showing: a move that beat a tackle, a big hit, a fumble. */
function calloutWord(e: PlayEvent): string | null {
  if (e.type === "Fumble") return "FUMBLE";
  const result = String(e.result);
  if (result === "escaped" || result === "broke free") {
    const mv = String(e.mv);
    return mv === "run through" ? "BROKEN" : mv.toUpperCase();
  }
  if (result === "down" && e.tech === "big hit") return "BIG HIT";
  return null;
}

/** How far (yards, down the screen) the ball carrier's name sits under him, and its size. */
const NAMEPLATE_DROP = 1.15;
const NAMEPLATE_SIZE: [number, number] = [3, 0.75];

/** One scene's label sprites' materials, drawn once each: the players'
 * labels, the ball carrier's nameplate, and the duel callouts (which fade,
 * so they get their own and never share one with a label). */
class Labels {
  private readonly labels = new Map<string, THREE.SpriteMaterial>();
  private readonly names = new Map<string, THREE.SpriteMaterial>();
  private readonly callouts = new Map<string, THREE.SpriteMaterial>();

  label(text: string, color = "#ffffff"): THREE.SpriteMaterial {
    return Labels.get(this.labels, `${text}|${color}`, () => labelMaterial(text, color));
  }

  name(text: string): THREE.SpriteMaterial {
    return Labels.get(this.names, text, () => nameMaterial(text));
  }

  callout(word: string): THREE.SpriteMaterial {
    return Labels.get(this.callouts, word, () => labelMaterial(word));
  }

  dispose() {
    for (const cache of [this.labels, this.names, this.callouts]) {
      for (const m of cache.values()) {
        m.map?.dispose();
        m.dispose();
      }
      cache.clear();
    }
  }

  private static get(cache: Map<string, THREE.SpriteMaterial>, key: string, make: () => THREE.SpriteMaterial) {
    let m = cache.get(key);
    if (!m) cache.set(key, (m = make()));
    return m;
  }
}

/** A nameplate: `text` in white with a thin dark outline on a faint pill. */
function nameMaterial(text: string): THREE.SpriteMaterial {
  const canvas = document.createElement("canvas");
  canvas.width = 256;
  canvas.height = 64;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const font = (px: number) => `500 ${px}px "Barlow Condensed", "Arial Narrow", "Roboto Condensed", Arial, sans-serif`;
    ctx.font = font(40);
    const width = Math.min(ctx.measureText(text).width, 228);
    if (ctx.measureText(text).width > 228) ctx.font = font(Math.floor((40 * 228) / ctx.measureText(text).width));
    ctx.fillStyle = "rgba(10, 14, 11, 0.28)";
    ctx.beginPath();
    ctx.roundRect(128 - width / 2 - 12, 8, width + 24, 48, 10);
    ctx.fill();
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.lineJoin = "round";
    ctx.lineWidth = 5;
    ctx.strokeStyle = "rgba(0, 0, 0, 0.7)";
    ctx.strokeText(text, 128, 34);
    ctx.fillStyle = "#ffffff";
    ctx.fillText(text, 128, 34);
  }
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return new THREE.SpriteMaterial({ map: texture, depthTest: false });
}

/** A label sprite's material: `text` in `color` (white by default), outlined. */
function labelMaterial(text: string, color = "#ffffff"): THREE.SpriteMaterial {
  const canvas = document.createElement("canvas");
  canvas.width = 128;
  canvas.height = 64;
  const ctx = canvas.getContext("2d");
  if (ctx) {
    const font = (px: number) => `700 ${px}px "Barlow Condensed", "Arial Narrow", "Roboto Condensed", Arial, sans-serif`;
    ctx.font = font(40);
    const width = ctx.measureText(text).width;
    if (width > 116) ctx.font = font(Math.floor((40 * 116) / width));
    ctx.textAlign = "center";
    ctx.textBaseline = "middle";
    ctx.lineWidth = 8;
    ctx.strokeStyle = "rgba(0,0,0,0.75)";
    ctx.strokeText(text, 64, 34);
    ctx.fillStyle = color;
    ctx.fillText(text, 64, 34);
  }
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return new THREE.SpriteMaterial({ map: texture, depthTest: false });
}

/** Goal posts: a gooseneck behind the end line at `x` (`back` the way out of
 * the field), a crossbar 10 ft up, and uprights 18.5 ft apart. Yards. */
function goalPost(x: number, y: number, back: number): THREE.Group {
  const g = new THREE.Group();
  const yellow = new THREE.MeshLambertMaterial({ color: "#f2d23c" });
  const bar = (length: number, radius = 0.09) => new THREE.Mesh(new THREE.CylinderGeometry(radius, radius, length, 10), yellow);
  const CROSSBAR = 10 / 3;
  const WIDTH = 18.5 / 3;
  const UPRIGHT = 9;
  const OFFSET = 2;
  const base = bar(CROSSBAR, 0.14);
  base.position.set(x + back * OFFSET, CROSSBAR / 2, y);
  const neck = bar(OFFSET, 0.12);
  neck.rotation.z = Math.PI / 2;
  neck.position.set(x + (back * OFFSET) / 2, CROSSBAR, y);
  const cross = bar(WIDTH);
  cross.rotation.x = Math.PI / 2;
  cross.position.set(x, CROSSBAR, y);
  g.add(base, neck, cross);
  for (const side of [-1, 1]) {
    const up = bar(UPRIGHT, 0.07);
    up.position.set(x, CROSSBAR + UPRIGHT / 2, y + (side * WIDTH) / 2);
    g.add(up);
  }
  return g;
}
