// 相関図（static/network.js）が使う 3D の library を、1 つの file に束ねる入口。
// three は 1 つだけ入る（3d-force-graph と three-spritetext も同じ three を引く。build.mjs が確かめる）。
import ForceGraph3D from '3d-force-graph';
import * as THREE from 'three';
import SpriteText from 'three-spritetext';
import { UnrealBloomPass } from 'three/examples/jsm/postprocessing/UnrealBloomPass.js';

window.CallboardNetwork3D = Object.freeze({ ForceGraph3D, THREE, SpriteText, UnrealBloomPass });
