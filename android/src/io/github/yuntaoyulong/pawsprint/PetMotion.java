package io.github.yuntaoyulong.pawsprint;

/**
 * Touch-driven playback of PawSprint's 44 x 8 atlas. Times are monotonic
 * milliseconds. Row zero faces east, then headings increase clockwise.
 * A touch or menu action should redraw immediately and replace any old timer.
 */
final class PetMotion {
    private static final int STAND = 16, LAND = 25, STOP = 1500, SLEEP = 8000;
    private static final int[] STEPS = {0, 72, 154, 248, 356, 479, 620, 780, 880};
    private static final int[] DINNER = {0, 1, 2, 3, 4, 3, 5, 6, 5, 3, 4, 5, 6, 7, 7, 7};

    private long lastMove, stopped, lastRun, turnStart;
    private int face = 4, turnFrom, turnSteps;
    private float vx, vy, pendingX, pendingY, speed, phase, travel;
    private boolean running, ran, touching;
    private int action = -1, scene = -1, nextScene, nextDelay;

    PetMotion(long now) {
        idle(now);
    }

    void idle(long now) {
        lastMove = stopped = now;
        running = ran = touching = false;
        action = scene = -1;
        turnSteps = 0;
        vx = vy = pendingX = pendingY = speed = phase = travel = 0;
    }

    void begin(long now) {
        idle(now);
        touching = true;
    }

    void move(float dxDp, float dyDp, long now) {
        if (!touching) begin(now);
        pendingX += dxDp;
        pendingY += dyDp;
        float distance = (float) Math.hypot(pendingX, pendingY);
        if (distance < 0.5f) return;
        float dx = pendingX / distance, dy = pendingY / distance;
        pendingX = pendingY = 0;

        long elapsed = now - lastMove;
        boolean first = travel == 0 || elapsed >= 180;
        if (first) {
            travel = phase = 0;
            running = ran = false;
        }
        float dt = Math.max(5, Math.min(50, elapsed));
        float instant = Math.min(4000, distance * 1000 / dt);
        speed = first ? instant : 0.72f * speed + 0.28f * instant;
        running = speed > (running ? 385 : 520);
        if (running) {
            lastRun = now;
            ran = true;
        }

        // Reverse immediately, but filter jitter near the boundary between
        // two neighbouring directions before quantising the heading.
        float mix = first || vx * dx + vy * dy <= 0 ? 1 : 0.48f;
        vx += mix * (dx - vx);
        vy += mix * (dy - vy);
        double angle = Math.atan2(vy, vx) * (4 / Math.PI);
        double diff = (angle - face + 20) % 8 - 4;
        if (first || Math.abs(diff) > 0.58) {
            int target = (int) Math.round(angle) & 7;
            if (first || face != target) {
                turnFrom = heading(now);
                turnSteps = (target - turnFrom) & 7;
                if (turnSteps > 4) turnSteps -= 8;
                if (first || Math.abs(turnSteps) < 2) turnSteps = 0;
                turnStart = now;
                face = target;
            }
        }
        phase = (phase + Math.min(distance / (running ? 27f : 12f), dt * 0.029f)) % 8;
        travel += distance;
        lastMove = now;
    }

    private int heading(long now) {
        long steps = (now - turnStart) / 30;
        if (steps >= Math.abs(turnSteps)) return face;
        return (turnFrom + Integer.signum(turnSteps) * ((int) steps + 1)) & 7;
    }

    void release(long now) {
        if (!touching) return;
        touching = false;
        // A finger may rest on the glass long after the paws have settled.
        // Start the idle clock here without replaying the final stride.
        stopped = now;
    }

    void play(int row, long now) {
        idle(now);
        if (row >= 0 && row < 44) action = row;
    }

    private int frame(int row, int col, long wait) {
        nextDelay = (int) Math.max(1, Math.min(1000, wait));
        return row * 8 + col;
    }

    private int clip(int row, long t, int period) {
        return frame(row, (int) (t / period % 8), period - t % period);
    }

    private int sleep(int row, long t) {
        if (t < 1260) return clip(row, t, 210);
        t -= 1260;
        return frame(row, 6 + (int) (t / 900 % 2), 900 - t % 900);
    }

    private int rest(long t) {
        // Advance the cycle only when the cats actually reach an idle pose.
        if (scene == -1) {
            scene = nextScene;
            nextScene = (nextScene + 1) % 4;
        }
        if (t >= SLEEP) return sleep((scene & 1) == 0 ? 24 : 43, t - SLEEP);
        long elapsed = t - STOP;
        int duration = scene == 0 ? 1000 : scene == 1 ? 1520 : 3040;
        if (elapsed < duration) {
            if (scene == 0 && elapsed >= 735) return frame(17, 7, duration - elapsed);
            return clip(scene == 0 ? 17 : 39 + scene, elapsed, scene == 0 ? 105 : 190);
        }
        int row = scene == 1 ? 18 : scene == 2 ? 17 : 20;
        int period = row == 18 ? 180 : row == 17 ? 160 : 300;
        elapsed -= duration;
        if (elapsed >= 7 * period) return frame(row, 7, SLEEP - t);
        return clip(row, elapsed, period);
    }

    private static int period(int row) {
        switch (row) {
            case 33: case 34: return 75;
            case 35: case 38: return 95;
            case 36: case 37: return 65;
            case 39: return 100;
            case 20: return 300;
            case 22: return 200;
            case 17: return 105;
            default: return 190;
        }
    }

    int cell(long now) {
        long t = now - stopped;
        if (action >= 0) {
            if (action == 24 || action == 43) return sleep(action, t);
            if (action == 23) {
                if (t < 4800) return frame(23, DINNER[(int) (t / 300)], 300 - t % 300);
                if (t < 6900) return clip(20, t - 4800, 300);
                if (t < SLEEP) return frame(20, 7, SLEEP - t);
                return sleep(24, t - SLEEP);
            }
            int row = action;
            if (row == 21) {
                if (t < 1360) return clip(21, t, 85);
                t -= 1360;
                row = 22;
            }
            int ms = period(row);
            if (t < 8 * ms) return clip(row, t, ms);
            t -= 8 * ms;
        }
        if (!touching && t >= STOP) return rest(t);

        long turn = now - turnStart;
        if (turn < 30 * Math.abs(turnSteps)) {
            return frame(STAND, heading(now), 30 - turn % 30);
        }
        long since = now - lastMove;
        if (travel > 0 && since < 40) {
            return frame((running ? 8 : 0) + face, (int) phase, 40 - since);
        }
        if (travel >= 4 && since < 1380) {
            long landing = since - 40;
            boolean fast = ran && lastMove - lastRun <= 220;
            if (fast) {
                if (landing < 460) {
                    // Match the desktop's linear fall from 28 to 12 frames/s.
                    double stride = phase + landing * (0.028 - 0.0000174 * landing);
                    return frame(8 + face, (int) stride % 8, Math.min(30, 460 - landing));
                }
                landing -= 460;
            }
            for (int i = 0; i < 8; i++) {
                // Without a sprint tail the last few steps take slightly longer.
                int end = STEPS[i + 1];
                if (!fast) end = (end * 8 + 6) / 7;
                if (landing < end) return frame(LAND + face, i, end - landing);
            }
        }
        return frame(STAND, face, touching ? 1000 : STOP - t);
    }

    int delay(long now) {
        cell(now);
        return nextDelay;
    }
}
