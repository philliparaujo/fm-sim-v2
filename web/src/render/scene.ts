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
// Layers: field, the line of scrimmage and line to gain (always on), debug
// overlays drawn from the play's diagram (routes, zones, man matchups, run
// path, the pass's aim point and flight; toggleable), then players and the
// ball. Rings at a player's feet show who has the ball, who is blocked or
// stunned, who is tracking a pass, and whom the QB is reading.
//
// Players are drawn at their real size (height and build from the roster):
// legs, a torso with shoulder pads, arms, a helmet with a facemask showing
// which way he faces. The sim sends each body's facing and pose (see
// sim/src/body.rs); the figure animates them: a runner's stride and lean, a
// plant and lean before a juke and the hard cut after it, a full turn for a
// spin, the arm out for a stiff-arm, the shoulder down for a truck, tucked
// legs over a hurdle, a tackler breaking down or diving, arms wrapped in a
// pile, the passer's throwing arm, and a fall: he topples the way he's going
// down and lies flat until he gets up. Callouts (floating words for a move
// that worked, a big hit or a fumble) are toggleable.

import * as THREE from "three";
import { H, P, type PlayEvent, type PlayInfo, type PlayLog, type Pose, type SimMeta, type Vec2 } from "../lib/sim";
import { paintField } from "./fieldTexture";

export type CameraMode = "all22" | "broadcast" | "game";

const OFFENSE_COLOR = "#2f7de1";
const DEFENSE_COLOR = "#e04a3c";
const ROUTE_COLOR = "#cfe3ff";
const ZONE_COLOR = "#ff9a8a";
const RUN_COLOR = "#ffd23f";
const ARC_COLOR = "#ffffff";
const LOS_COLOR = "#4aa3ff";
const FIRST_DOWN_COLOR = "#f2d14b";
/** Facing turn rate (radians per sim second) and how long a fall takes to hit the turf. */
const TURN_RATE = 14;
const TOPPLE_SECONDS = 0.35;
const GET_UP_RATE = 5;
/** Stride length (yards per leg cycle) for the running animation. */
const STRIDE = 2.2;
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
  private readonly lookAt = new THREE.Vector3();
  private man: [number, number][] = [];
  private mode: CameraMode = "all22";
  private aspect = 1;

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

    const texture = new THREE.CanvasTexture(paintField(field));
    texture.colorSpace = THREE.SRGBColorSpace;
    texture.anisotropy = this.renderer.capabilities.getMaxAnisotropy();
    const turf = new THREE.Mesh(
      new THREE.PlaneGeometry(field.length, field.width),
      new THREE.MeshLambertMaterial({ map: texture }),
    );
    // Rotating -90° about X maps texture-down (canvas +y) to world +z, i.e. sim +y.
    turf.rotation.x = -Math.PI / 2;
    turf.position.set(field.length / 2, 0, field.width / 2);
    this.scene.add(turf);

    this.losLine = fieldLine(field.width, LOS_COLOR);
    this.firstDownLine = fieldLine(field.width, FIRST_DOWN_COLOR);
    this.scene.add(this.losLine, this.firstDownLine);

    this.scene.add(this.overlay);
    this.callout.scale.set(6, 3, 1);
    this.callout.visible = false;
    this.scene.add(this.callout);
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
      this.tokens.push(new Token(i < 11));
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
    info.players.forEach((p, i) => this.tokens[i]?.setPlayer(p.label, p.height, p.mass));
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
        this.callout.material = labelMaterial(word);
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
    for (let p = 0; p < count; p++) {
      const o = header + p * stride;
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
    this.renderer.dispose();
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

/** How the figure is posed this frame (radians; `crouch` 0–1). */
type Stance = {
  pitch: number;
  roll: number;
  twist: number;
  crouch: number;
  /**
   * Arms: raised forward (0 down, π/2 straight out, π overhead), then turned
   * toward his left by the second angle, and spread out sideways by the third.
   */
  armL: [number, number, number];
  armR: [number, number, number];
  /** Legs: forward swing each; `tuck` draws both up (hurdle). */
  legL: number;
  legR: number;
  tuck: number;
  wide: number;
};

const unitBox = (() => {
  const g = new THREE.BoxGeometry(1, 1, 1);
  g.translate(0, 0.5, 0);
  return g;
})();
const hangingBox = (() => {
  const g = new THREE.BoxGeometry(1, 1, 1);
  g.translate(0, -0.5, 0);
  return g;
})();
const helmetGeometry = new THREE.SphereGeometry(1, 16, 12);
const shadowGeometry = new THREE.CircleGeometry(1, 20);
const ringGeometry = new THREE.RingGeometry(0.62, 0.8, 28);

const PANTS = new THREE.MeshLambertMaterial({ color: "#d9d9d2" });
const MASK = new THREE.MeshLambertMaterial({ color: "#9aa0a6" });
const SHADOW = new THREE.MeshBasicMaterial({ color: "#000000", transparent: true, opacity: 0.28, depthWrite: false });
const TEAM = {
  offense: {
    jersey: new THREE.MeshLambertMaterial({ color: OFFENSE_COLOR }),
    helmet: new THREE.MeshLambertMaterial({ color: "#1d4f93" }),
  },
  defense: {
    jersey: new THREE.MeshLambertMaterial({ color: DEFENSE_COLOR }),
    helmet: new THREE.MeshLambertMaterial({ color: "#8f2a20" }),
  },
};

/**
 * One player at real size. `group` sits at his feet; `yaw` turns him to face;
 * `body` tips about his feet (lean, fall); limbs hang from hip and shoulder
 * pivots. Sim directions map onto his local frame as +x forward and +z to his
 * left (the facing turned a quarter turn counterclockwise in the sim frame).
 */
class Token {
  readonly group = new THREE.Group();
  height = 2.05;
  private readonly yaw = new THREE.Group();
  private readonly body = new THREE.Group();
  private readonly torso: THREE.Mesh;
  private readonly helmet: THREE.Mesh;
  private readonly mask: THREE.Mesh;
  private readonly arms: [THREE.Group, THREE.Group];
  private readonly legs: [THREE.Group, THREE.Group];
  private readonly label: THREE.Sprite;
  private readonly ring: THREE.Mesh<THREE.RingGeometry, THREE.MeshBasicMaterial>;
  private readonly shadow: THREE.Mesh;
  private width = 0.55;
  /** Smoothed facing (sim radians), the stride phase, and how far over he is (0 up, 1 flat). */
  private heading = 0;
  private stride = 0;
  private over = 0;
  /** The fall he's in: which way he's going down (sim radians), and forward (+1) or backward (−1). */
  private fall: { yaw: number; sign: number } | null = null;

  constructor(offense: boolean) {
    const team = offense ? TEAM.offense : TEAM.defense;
    this.shadow = new THREE.Mesh(shadowGeometry, SHADOW);
    this.shadow.rotation.x = -Math.PI / 2;
    this.group.add(this.shadow);
    this.ring = new THREE.Mesh(ringGeometry, new THREE.MeshBasicMaterial({ transparent: true, opacity: 0.9 }));
    this.ring.rotation.x = -Math.PI / 2;
    this.ring.visible = false;
    this.group.add(this.ring);
    this.group.add(this.yaw);
    this.yaw.add(this.body);

    const limb = (material: THREE.Material) => {
      const pivot = new THREE.Group();
      pivot.add(new THREE.Mesh(hangingBox, material));
      this.body.add(pivot);
      return pivot;
    };
    this.legs = [limb(PANTS), limb(PANTS)];
    this.arms = [limb(team.jersey), limb(team.jersey)];
    this.torso = new THREE.Mesh(unitBox, team.jersey);
    this.helmet = new THREE.Mesh(helmetGeometry, team.helmet);
    this.mask = new THREE.Mesh(unitBox, MASK);
    this.body.add(this.torso, this.helmet, this.mask);

    this.label = new THREE.Sprite(labelMaterial("?"));
    this.label.scale.set(1.6, 0.8, 1);
    this.label.renderOrder = 10;
    this.group.add(this.label);
    this.setPlayer("?", 2.05, 220);
  }

  /** Who he is this play: his role label, height (yards) and weight (pounds). */
  setPlayer(label: string, height: number, mass: number) {
    this.label.material = labelMaterial(label);
    const h = height;
    // Shoulder pads: about 20 inches on a 200 lb player, 23 on a lineman.
    const w = Math.min(0.68, Math.max(0.5, 0.55 + (mass - 200) * 0.0011));
    const depth = w * 0.55;
    this.height = h;
    this.width = w;
    const hip = h * 0.48;
    const shoulder = h * 0.8;
    this.legs.forEach((leg, k) => {
      leg.position.set(0, hip, (k === 0 ? 1 : -1) * w * 0.2);
      leg.children[0].scale.set(depth * 0.6, hip, w * 0.32);
    });
    this.arms.forEach((arm, k) => {
      arm.position.set(0, shoulder - 0.04, (k === 0 ? 1 : -1) * (w / 2 + 0.05));
      arm.children[0].scale.set(0.13, h * 0.34, 0.13);
    });
    this.torso.position.set(0, hip, 0);
    this.torso.scale.set(depth, shoulder - hip, w);
    const r = 0.14;
    this.helmet.position.set(0, h - r, 0);
    this.helmet.scale.setScalar(r);
    this.mask.position.set(r * 0.9, h - r * 1.7, 0);
    this.mask.scale.set(0.06, r * 1.1, r * 1.3);
    this.label.position.y = h + 0.7;
    this.shadow.scale.setScalar(w * 0.65);
  }

  /** `seconds`: sim time since the last frame (`Infinity` snaps him into place). */
  place(f: BodyFrame, flags: SimMeta["flags"], seconds: number) {
    const dt = Math.min(seconds, 0.25);
    this.group.position.set(f.x, f.z, f.y);
    // His shadow and state ring stay on the turf when he leaves it.
    this.shadow.position.y = 0.012 - f.z;
    this.ring.position.y = LAYER.rings - f.z;
    const order = ["carrier", "engaged", "stunned", "tracking", "read"] as const;
    const state = order.find((k) => f.flags & flags[k]) ?? null;
    this.ring.visible = state !== null;
    if (state) this.ring.material.color.set(RING_COLORS[state]);

    // Facing: turn toward the sim's, at a human rate.
    if (!Number.isFinite(seconds)) this.heading = f.facing;
    else this.heading += clampAngle(wrapAngle(f.facing - this.heading), TURN_RATE * dt);
    if (f.speed > 0.3) this.stride += ((f.speed * dt) / STRIDE) * Math.PI * 2;

    // Falls: he topples the way he's going down, and gets back up after.
    let yaw = this.heading;
    if (f.pose === "fall") {
      if (!this.fall) {
        const forward = Math.cos(f.dir - this.heading) >= 0;
        this.fall = { yaw: forward ? f.dir : f.dir + Math.PI, sign: forward ? 1 : -1 };
      }
      this.over = Number.isFinite(seconds) ? Math.min(1, Math.max(this.over, f.t / TOPPLE_SECONDS)) : 1;
    } else {
      this.over = Number.isFinite(seconds) ? Math.max(0, this.over - GET_UP_RATE * dt) : 0;
      if (this.over === 0) this.fall = null;
    }
    if (this.fall) {
      yaw = this.fall.yaw;
      this.heading = yaw;
    }

    const s = this.stance(f);
    if (this.fall) {
      // Toppling: pitch over toward the ground about his feet, sliding so
      // he lands centered on his spot.
      const a = (Math.PI / 2) * easeOut(this.over) * this.fall.sign;
      s.pitch = a;
      s.roll = 0;
      s.crouch = 0;
      s.armL = [1.2, 0, 0.3];
      s.armR = [1.2, 0, 0.3];
      s.legL = s.legR = 0;
      this.body.position.set(-Math.sin(a) * this.height * 0.45, 0, 0);
    } else {
      this.body.position.set(0, 0, 0);
    }
    this.yaw.rotation.y = -(yaw + s.twist);
    this.body.rotation.set(s.roll, 0, -s.pitch, "XYZ");
    this.body.scale.set(1, 1 - 0.18 * s.crouch, 1);
    const [armL, armR] = this.arms;
    armL.rotation.set(-s.armL[2], -s.armL[1], s.armL[0], "XYZ");
    armR.rotation.set(s.armR[2], -s.armR[1], s.armR[0], "XYZ");
    const [legL, legR] = this.legs;
    legL.rotation.set(-s.wide, 0, s.legL, "XYZ");
    legR.rotation.set(s.wide, 0, s.legR, "XYZ");
    const tucked = 1 - 0.4 * Math.sin(Math.min(s.tuck, Math.PI / 2));
    legL.scale.y = legR.scale.y = tucked;
  }

  /** The figure's stance for a pose. */
  private stance(f: BodyFrame): Stance {
    const run = Math.min(f.speed / 9, 1);
    const swing = Math.sin(this.stride) * 0.75 * run;
    const s: Stance = {
      pitch: 0.18 * run,
      roll: 0,
      twist: 0,
      crouch: 0,
      armL: [0.15 - swing * 0.8, 0, 0.08],
      armR: [0.15 + swing * 0.8, 0, 0.08],
      legL: swing,
      legR: -swing,
      tuck: 0,
      wide: 0.04,
    };
    // The pose's direction in his own frame: ahead (`fwd`) and to his left (`left`).
    const rel = wrapAngle(f.dir - this.heading);
    const fwd = Math.cos(rel);
    const left = Math.sin(rel);
    const toward = (raise: number): [number, number, number] => [raise, rel, 0];
    const side = left >= 0 ? 1 : -1;
    const t = Math.min(Math.max(f.t, 0), 1);
    const arc = Math.sin(Math.PI * t);
    switch (f.pose) {
      case "block":
        s.pitch = 0.3;
        s.crouch = 0.35;
        s.armL = [1.35, 0.15, 0];
        s.armR = [1.35, -0.15, 0];
        s.legL = 0.35;
        s.legR = -0.25;
        s.wide = 0.15;
        break;
      case "setJuke":
        // Plants and sells it toward the tackler.
        s.roll = side * 0.4 * t;
        s.crouch = 0.3 * t;
        s.wide = 0.1 + 0.25 * t;
        s.armL = [0.5, 0, 0.3 * t];
        s.armR = [0.5, 0, 0.3 * t];
        break;
      case "juke":
        // Then cuts hard the other way, leaning into it.
        s.roll = side * 0.55 * arc;
        s.twist = side * 0.35 * arc;
        s.crouch = 0.3 * arc;
        s.wide = 0.25 * arc;
        if (side > 0) s.armL = [0.4, 0, 0.9 * arc];
        else s.armR = [0.4, 0, 0.9 * arc];
        break;
      case "spin":
        // A full turn, away from the tackler, arms out.
        s.twist = side * Math.PI * 2 * easeInOut(t);
        s.crouch = 0.25;
        s.armL = [0.6, 0, 0.9];
        s.armR = [0.6, 0, 0.9];
        break;
      case "setStiffArm":
      case "stiffArm": {
        const reach = f.pose === "stiffArm" ? Math.min(1, t * 3 + 0.6) : 0.55 * t;
        const arm = toward(0.4 + 1.2 * reach);
        if (side > 0) s.armL = arm;
        else s.armR = arm;
        s.roll = -side * 0.2 * reach;
        break;
      }
      case "setTruck":
      case "truck": {
        const lower = f.pose === "truck" ? 1 - 0.5 * t : t;
        s.pitch = 0.2 + 0.45 * lower;
        s.crouch = 0.3 * lower;
        s.roll = side * 0.2 * lower;
        s.armL = [0.9, 0.3, 0];
        s.armR = [0.9, -0.3, 0];
        break;
      }
      case "hurdle":
        s.tuck = 1.4 * arc;
        s.legL = 1.1 * arc;
        s.legR = -0.6 * arc;
        s.pitch = 0.35 * arc;
        s.armL = [1.0, 0, 0.5];
        s.armR = [1.0, 0, 0.5];
        break;
      case "lunge":
        // Grabbing at air as he goes past.
        s.pitch = 0.25 + 0.55 * Math.sin(Math.PI * Math.min(t * 1.4, 1));
        s.armL = [1.6, 0.2, 0];
        s.armR = [1.6, -0.2, 0];
        break;
      case "bigHit":
        s.pitch = 0.45;
        s.crouch = 0.35;
        s.roll = side * 0.25;
        s.armL = [0.9, 0.3, 0];
        s.armR = [0.9, -0.3, 0];
        break;
      case "breakDown":
        s.pitch = 0.2;
        s.crouch = 0.5 * t;
        s.wide = 0.3 * t;
        s.armL = [0.9, 0, 0.35];
        s.armR = [0.9, 0, 0.35];
        s.legL = s.legR = 0;
        break;
      case "dive":
        s.pitch = 0.3 + 1.0 * t;
        s.armL = [1.4 + 1.2 * t, 0, 0];
        s.armR = [1.4 + 1.2 * t, 0, 0];
        s.legL = s.legR = -0.3 * t;
        break;
      case "wrap":
        s.pitch = 0.4;
        s.crouch = 0.3;
        s.armL = [1.4, -0.5, 0];
        s.armR = [1.4, 0.5, 0];
        break;
      case "held":
        s.pitch = 0.4 * Math.max(fwd, 0.3);
        s.crouch = 0.25;
        s.armL = [0.5, 0, 0.1];
        s.armR = [0.5, 0, 0.1];
        break;
      case "throw":
        // Cocks the ball behind his head, then whips it forward.
        s.armR = t < 0.55 ? [-2.0 * (t / 0.55), 0, 0.3] : [-2.0 + 3.4 * ((t - 0.55) / 0.45), 0, 0.3];
        s.armL = [1.0, -0.4, 0];
        s.twist = t < 0.55 ? 0.3 : 0.3 - 0.6 * ((t - 0.55) / 0.45);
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

function easeInOut(t: number): number {
  return t < 0.5 ? 2 * t * t : 1 - 2 * (1 - t) * (1 - t);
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

const labelCache = new Map<string, THREE.SpriteMaterial>();

function labelMaterial(text: string): THREE.SpriteMaterial {
  let material = labelCache.get(text);
  if (!material) {
    const canvas = document.createElement("canvas");
    canvas.width = 128;
    canvas.height = 64;
    const ctx = canvas.getContext("2d");
    if (ctx) {
      const font = (px: number) => `700 ${px}px "Arial Narrow", "Roboto Condensed", Arial, sans-serif`;
      ctx.font = font(40);
      const width = ctx.measureText(text).width;
      if (width > 116) ctx.font = font(Math.floor((40 * 116) / width));
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.lineWidth = 8;
      ctx.strokeStyle = "rgba(0,0,0,0.75)";
      ctx.strokeText(text, 64, 34);
      ctx.fillStyle = "#ffffff";
      ctx.fillText(text, 64, 34);
    }
    const texture = new THREE.CanvasTexture(canvas);
    texture.colorSpace = THREE.SRGBColorSpace;
    material = new THREE.SpriteMaterial({ map: texture, depthTest: false });
    labelCache.set(text, material);
  }
  return material;
}
