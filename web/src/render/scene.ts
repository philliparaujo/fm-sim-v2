// Three.js scene for watching the sim.
//
// The camera is renderer-only state: it reads interpolated snapshots and never
// feeds anything back into the sim. Sim coordinates (x, y, z = height) map to
// Three.js as (x, z, y): Three is y-up, and the turf is the XZ plane.

import * as THREE from "three";
import type { SimMeta } from "../lib/sim";
import { paintField } from "./fieldTexture";

export type CameraMode = "all22" | "broadcast";

const OFFENSE_COLOR = "#2f7de1";
const DEFENSE_COLOR = "#e04a3c";
const TOKEN_RADIUS = 0.55;
const TOKEN_HEIGHT = 0.45;
/** The real ball is ~0.3 yd long; drawn larger so it reads from the All-22 view. */
const BALL_SCALE = 2.2;

export class FieldScene {
  private readonly renderer: THREE.WebGLRenderer;
  private readonly scene = new THREE.Scene();
  private readonly all22: THREE.OrthographicCamera;
  private readonly broadcast: THREE.PerspectiveCamera;
  private readonly tokens: THREE.Group[] = [];
  private readonly ball: THREE.Mesh;
  private readonly shadow: THREE.Mesh<THREE.CircleGeometry, THREE.MeshBasicMaterial>;
  private readonly lookAt = new THREE.Vector3();
  private mode: CameraMode = "all22";
  private aspect = 1;

  constructor(
    canvas: HTMLCanvasElement,
    private readonly meta: SimMeta,
    slots: Uint8Array,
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

    const tokenGeometry = new THREE.CylinderGeometry(TOKEN_RADIUS, TOKEN_RADIUS, TOKEN_HEIGHT, 28);
    tokenGeometry.translate(0, TOKEN_HEIGHT / 2, 0);
    const materials = {
      offense: new THREE.MeshLambertMaterial({ color: OFFENSE_COLOR }),
      defense: new THREE.MeshLambertMaterial({ color: DEFENSE_COLOR }),
    };
    for (const slot of slots) {
      const group = new THREE.Group();
      const offense = meta.slotIsOffense(slot);
      group.add(new THREE.Mesh(tokenGeometry, offense ? materials.offense : materials.defense));
      group.add(labelSprite(meta.slotLabel(slot)));
      this.scene.add(group);
      this.tokens.push(group);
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

    this.broadcast = new THREE.PerspectiveCamera(32, 1, 0.5, 500);
    this.lookAt.set(field.length / 2, 0, field.width / 2);
  }

  setMode(mode: CameraMode) {
    this.mode = mode;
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
  }

  /**
   * Draws the state between two consecutive snapshots: `alpha` 0 → `prev`, 1 → `curr`.
   * `frameSeconds` is real time since the last frame (for camera smoothing).
   */
  update(prev: Float32Array, curr: Float32Array, alpha: number, frameSeconds: number) {
    const { header, stride } = this.meta.layout;
    const lerp = (i: number) => prev[i] + (curr[i] - prev[i]) * alpha;

    const count = Math.min(curr[4], this.tokens.length);
    for (let p = 0; p < count; p++) {
      const o = header + p * stride;
      this.tokens[p].position.set(lerp(o), 0, lerp(o + 1));
    }

    const [bx, by, bz] = [lerp(0), lerp(1), lerp(2)];
    this.ball.position.set(bx, bz, by);
    const vx = curr[0] - prev[0];
    const vy = curr[1] - prev[1];
    if (vx * vx + vy * vy > 1e-6) this.ball.rotation.y = -Math.atan2(vy, vx);
    this.shadow.position.set(bx, 0.03, by);
    this.shadow.scale.setScalar(1 + bz * 0.12);
    this.shadow.material.opacity = 0.35 / (1 + bz * 0.25);

    if (this.mode === "broadcast") this.directBroadcast(bx, by, frameSeconds);
  }

  render() {
    this.renderer.render(this.scene, this.mode === "all22" ? this.all22 : this.broadcast);
  }

  dispose() {
    this.renderer.dispose();
  }

  /** Placeholder camera director: a high sideline camera that eases after the ball. */
  private directBroadcast(ballX: number, ballY: number, frameSeconds: number) {
    const { field } = this.meta;
    const ease = 1 - Math.exp(-frameSeconds * 2.5);
    const goalX = ballX + 6; // lead slightly toward the direction of attack
    const goalZ = (ballY + field.width / 2) / 2;
    this.lookAt.x += (goalX - this.lookAt.x) * ease;
    this.lookAt.z += (goalZ - this.lookAt.z) * ease;
    this.broadcast.position.set(this.lookAt.x, 34, field.width + 42);
    this.broadcast.lookAt(this.lookAt);
  }
}

const labelCache = new Map<string, THREE.SpriteMaterial>();

function labelSprite(text: string): THREE.Sprite {
  let material = labelCache.get(text);
  if (!material) {
    const canvas = document.createElement("canvas");
    canvas.width = 128;
    canvas.height = 64;
    const ctx = canvas.getContext("2d");
    if (ctx) {
      ctx.font = `700 40px "Arial Narrow", "Roboto Condensed", Arial, sans-serif`;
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
  const sprite = new THREE.Sprite(material);
  sprite.scale.set(1.6, 0.8, 1);
  sprite.position.y = TOKEN_HEIGHT + 0.6;
  sprite.renderOrder = 10;
  return sprite;
}
