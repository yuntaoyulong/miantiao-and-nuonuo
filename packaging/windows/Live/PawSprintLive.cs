// Windows PowerShell 5.1 loads this source through its built-in Add-Type.
// The window holds the two pets only. The system cursor owns the hotspot.
using System;
using System.ComponentModel;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;

namespace PawSprint {
    internal enum Gesture { None, Dinner, Play }

    // Keep only the most recent three seconds of motion in logical pixels.
    // Recognition runs once per stop. The ring avoids allocations per sample.
    internal sealed class Trail {
        struct Sample {
            public readonly double X, Y;
            public readonly long T;
            public Sample(long t, double x, double y) { T = t; X = x; Y = y; }
        }
        readonly Sample[] path = new Sample[640];
        int head, count;
        Sample At(int i) { return path[(head + i) % path.Length]; }
        public bool Pending { get { return count > 0; } }
        public void Add(long t, double x, double y) {
            while (count > 0 && (count == path.Length || t - At(0).T > 3000)) {
                head = (head + 1) % path.Length;
                --count;
            }
            // Match live/src/trails.rs even at 1 kHz: retain the endpoints
            // and no more than two points per 10 ms of motion.
            if (count >= 2 && t - At(count - 2).T < 10) --count;
            path[(head + count) % path.Length] = new Sample(t, x, y);
            ++count;
        }
        public void Clear() {
            if (count > 0) Array.Clear(path, 0, path.Length);
            head = count = 0;
        }
        public Gesture Finish() {
            Gesture action = Circle() ? Gesture.Dinner : Shake() ? Gesture.Play : Gesture.None;
            Clear();
            return action;
        }
        bool Circle() {
            if (count < 10) return false;
            Sample end = At(count - 1);
            double left = end.X, right = end.X, top = end.Y, bottom = end.Y;
            // Test suffixes so approaching the starting point does not count
            // against a circle. Require near closure and a full directed lap.
            for (int i = count - 2; i >= 0; --i) {
                Sample s = At(i);
                left = Math.Min(left, s.X); right = Math.Max(right, s.X);
                top = Math.Min(top, s.Y); bottom = Math.Max(bottom, s.Y);
                long duration = end.T - s.T;
                if (count - i < 10 || duration < 300) continue;
                double w = right - left, h = bottom - top, diameter = Math.Max(w, h);
                if (Math.Round(diameter) < 50 || Math.Min(w, h) < diameter * 0.63) continue;
                double dx = 2 * (s.X - end.X) / w, dy = 2 * (s.Y - end.Y) / h;
                if (dx * dx + dy * dy > 0.46 * 0.46) continue;
                if (Lap(i, duration, left + w / 2, top + h / 2, w / 2, h / 2)) return true;
            }
            return false;
        }
        bool Lap(int start, long duration, double cx, double cy, double rx, double ry) {
            double px = 0, py = 0, sweep = 0, turns = 0;
            for (int j = start; j < count; ++j) {
                Sample s = At(j);
                double x = (s.X - cx) / rx, y = (s.Y - cy) / ry;
                double r2 = x * x + y * y;
                if (r2 < 0.52 || r2 > 1.58) return false;
                if (j > start) {
                    double dx = x - px, dy = y - py;
                    if (j < count - 1 && dx * dx + dy * dy < 0.14 * 0.14) continue;
                    double step = Math.Atan2(px * y - py * x, px * x + py * y);
                    if (Math.Abs(step) >= 1.2) return false;
                    sweep += step;
                    turns += Math.Abs(step);
                }
                px = x; py = y;
            }
            sweep = Math.Abs(sweep);
            if (sweep < 5.80 || sweep > 6.77 || turns >= 8.3 || turns - sweep >= 1.45)
                return false;
            // A slow path clipped at three seconds can also look almost closed.
            return duration * 2 * Math.PI <= 3020 * sweep;
        }
        bool Shake() {
            if (count < 5) return false;
            Sample end = At(count - 1);
            double top = end.Y, bottom = end.Y;
            double shortest = Double.MaxValue, longest = 0;
            double start = end.X, extreme = end.X;
            int dir = 0, legs = 0;
            for (int i = count - 2; i >= 0; --i) {
                Sample s = At(i);
                if (end.T - s.T > 1600) break;
                top = Math.Min(top, s.Y); bottom = Math.Max(bottom, s.Y);
                if (dir == 0) {
                    if (Math.Abs(s.X - start) < 32) continue;
                    dir = Math.Sign(s.X - start);
                    extreme = s.X;
                } else if ((s.X - extreme) * dir > 0) {
                    extreme = s.X;
                } else if ((extreme - s.X) * dir >= 32) {
                    // Only a full retreat counts as a direction reversal.
                    double length = Math.Abs(extreme - start);
                    shortest = Math.Min(shortest, length);
                    longest = Math.Max(longest, length);
                    ++legs;
                    start = extreme; extreme = s.X; dir = -dir;
                }
                if (legs == 3) {
                    double length = Math.Abs(extreme - start);
                    double span = Math.Max(longest, length);
                    if (Math.Min(shortest, length) >= 0.45 * span && Math.Abs(end.X - extreme) <= 0.60 * span &&
                        bottom - top <= Math.Min(60, Math.Max(14, 0.38 * span))) return true;
                }
            }
            return false;
        }
    }

    // Stateless native messages feed this UI-thread state machine. Distances
    // use logical screen pixels, so the same gestures work on scaled displays.
    internal sealed class MousePlay {
        internal const ushort Left = 1, Right = 4, Middle = 16, Wheel = 0x400;
        const int WheelMS = 65, WheelCycle = 8 * WheelMS;
        long began, expires, lastLeft = -1, lastScroll = -1;
        int row, held, period, cue;
        public int TakeCue() { int value = cue; cue = 0; return value; }
        Point origin, leftOrigin;
        public bool Held { get { return held != 0; } }
        public bool Active { get { return row != 0; } }

        static double Distance2(Point a, Point b, double scale) {
            double dx = ((double)a.X - b.X) / scale, dy = ((double)a.Y - b.Y) / scale;
            return dx * dx + dy * dy;
        }
        void Start(long now, Point pt, int action, int ms) {
            began = now; origin = pt; row = action; period = ms; expires = now + 8 * ms;
            if (row != 39) cue = row == 33 ? 2 : row == 34 ? 1 : row == 36 || row == 37 ? 3 : 0;
        }
        // The low six RAWMOUSE bits are down/up pairs for L, R and M.
        // Ignore stray releases, including those arriving just after resume.
        public bool Input(long now, Point pt, double scale, ushort flags, short wheel) {
            int down = flags & 0x15, up = (flags >> 1) & 0x15;
            bool scroll = (flags & Wheel) != 0 && wheel != 0;
            if (down == 0 && (up & held) == 0 && !scroll) return false;
            held = (held | down) & ~up;
            if (row == 39) {
                if ((held & Left) != 0) return true;
                row = 0;
            }
            if ((down & Left) != 0) {
                bool twice = lastLeft >= 0 && now - lastLeft <= 320 && Distance2(pt, leftOrigin, scale) <= 64;
                leftOrigin = pt;
                lastLeft = twice ? -1 : now;
                Start(now, pt, twice ? 38 : 33, twice ? 95 : 75);
            } else if (down != 0) {
                lastLeft = -1;
                bool middle = (down & Middle) != 0;
                Start(now, pt, middle ? 35 : 34, middle ? 95 : 75);
            } else if (scroll) {
                lastLeft = -1;
                int direction = wheel > 0 ? 36 : 37;
                // Extend the same clock during a stream of wheel ticks.
                if (row == direction && now - lastScroll < 220) {
                    expires = now + WheelCycle;
                    origin = pt;
                } else Start(now, pt, direction, WheelMS);
                lastScroll = now;
            }
            return true;
        }
        public int Frame(long now, Point pt, double scale) {
            if ((held & Left) != 0 && row != 39 && Distance2(pt, leftOrigin, scale) >= 36) {
                lastLeft = -1;
                Start(now, pt, 39, 100);
            }
            if (row == 0) return -1;
            long slot = (now - began) / period;
            if (row == 39) return row * 8 + (int)(slot % 8);
            bool wheel = row == 36 || row == 37;
            if (Distance2(pt, origin, scale) > 36) {
                lastLeft = -1;
                cue = row = 0;
            } else if (now >= expires) row = 0;
            return row == 0 ? -1 : row * 8 + (int)(wheel ? slot % 8 : slot);
        }
    }

    // Match live/src/behavior.rs. A real stroke drives the gait and may
    // finish with a short, time-based slowdown without moving the hotspot.
    internal sealed class Motion {
        const int StopMS = 180, HoldMS = 40, RunOutMS = 460, SettleMS = 880, WalkStartMS = 356;
        static readonly int[] StepStarts = { 0, 72, 154, 248, WalkStartMS, 479, 620, 780 };
        static readonly int[] Dinner = { 0, 1, 2, 3, 4, 3, 5, 6, 5, 3, 4, 5, 6, 7, 7, 7 };
        readonly Trail trail = new Trail();
        readonly MousePlay play = new MousePlay();
        Gesture gesture;
        int rest = -1, used, stops;
        bool chooseRest = true;
        double dpiScale;
        int heading = 4, target = 4, x, y;
        double vx, vy, speed, phase, stroke;
        long moved = -1, lastRun = -1, nextTurn;
        long pivotStart = -1000, released = -1000;
        bool running, capture;
        Point anchor;

        // Only the pet window pauses. Its anchor is the pre-turn screen
        // position, after DPI scaling and edge offsets, not the cursor hotspot.
        public Point Position(long now, Point previous, Point goal) {
            if (capture) { anchor = previous; capture = false; }
            if (released < pivotStart) return anchor;
            if (now - released >= 70) return goal;
            double t = (now - released) / 70.0;
            t = t * t * (3 - 2 * t);
            return new Point(
                (int)Math.Round(anchor.X + (goal.X - anchor.X) * t),
                (int)Math.Round(anchor.Y + (goal.Y - anchor.Y) * t));
        }
        public void FollowDuringEvent() {
            // No deferred pivot or stale anchor after the system cursor changes.
            capture = false;
            pivotStart = released = -1000;
            heading = target;
            nextTurn = 0;
        }
        public long Idle(long now) { return now - moved; }
        public bool Interacting(long now) {
            long idle = Idle(now);
            return play.Active || (gesture != Gesture.None && idle >= StopMS && idle < 8000);
        }

        // Measure the 220 ms look-back at the final movement. The choice
        // between run and walk must not change halfway through the stop.
        bool RecentRun { get { return lastRun >= 0 && moved - lastRun <= 220; } }
        public bool Settling(long now) {
            return stroke >= 16 && Idle(now) < HoldMS + SettleMS + (RecentRun ? RunOutMS : -WalkStartMS);
        }
        int SlowdownFrame(int elapsed) {
            // Preserve the last gait phase for the run-out. The progressively
            // longer holds then let the cats lower their paws one at a time.
            if (RecentRun) {
                if (elapsed < RunOutMS) {
                    double step = phase + 0.028 * elapsed - 0.0000174 * elapsed * elapsed;
                    return (8 + heading) * 8 + (int)(step % 8);
                }
                elapsed -= RunOutMS;
            } else {
                elapsed += WalkStartMS;
            }
            int col = 0;
            while (col + 1 < StepStarts.Length && elapsed >= StepStarts[col + 1]) ++col;
            return (25 + heading) * 8 + col;
        }

        void ResetStroke(long now, int px, int py) {
            stroke = speed = phase = vx = vy = 0;
            lastRun = -1;
            running = false;
            trail.Clear();
            gesture = Gesture.None;
            x = px; y = py; moved = now;
            FollowDuringEvent();
        }
        int RestFrame(long idle) {
            // Use all four scenes before repeating one. The previous scene
            // stays excluded at cycle boundaries even after a change of pace.
            if (chooseRest && gesture == Gesture.None) {
                if (used == 15) used = stops = 0;
                int next = (heading / 2 + (RecentRun ? 1 : 0) + play.TakeCue() + stops + 2) & 3;
                while (next == rest || (used & (1 << next)) != 0) next = (next + 1) & 3;
                used |= 1 << next;
                ++stops;
                rest = next;
                chooseRest = false;
            }
            if (idle >= 8000) {
                long t = idle - 8000;
                int row = gesture == Gesture.None && (rest == 1 || rest == 2) ? 43 : 24;
                return row * 8 + (t < 1260 ? (int)(t / 210) : 6 + (int)((t - 1260) / 900 % 2));
            }
            if (rest == 0) {
                if (idle >= 2500) return 20 * 8 + Math.Min(7, (int)((idle - 2500) / 300));
                return 17 * 8 + Math.Min(7, (int)((idle - 1500) / 105));
            }
            int elapsed = (int)idle - 1500;
            int end = rest == 1 ? 1520 : 3040;
            if (elapsed < end) return (39 + rest) * 8 + elapsed / 190 % 8;
            int finish = rest == 1 ? 18 : rest == 2 ? 17 : 20;
            int period = rest == 1 ? 180 : rest == 2 ? 160 : 300;
            return finish * 8 + Math.Min(7, (elapsed - end) / period);
        }
        public int Update(long now, int px, int py, double scale, ushort flags = 0, short wheel = 0) {
            if (moved < 0 || dpiScale != scale) {
                // Never join points sampled in different monitor coordinate spaces.
                dpiScale = scale;
                ResetStroke(now, px, py);
            }
            Point pt = new Point(px, py);
            if (flags != 0 && play.Input(now, pt, scale, flags, wheel)) {
                ResetStroke(now, px, py);
                chooseRest = true;
            }
            int action = play.Frame(now, pt, scale);
            if (action >= 0) {
                if (play.Held || px != x || py != y) moved = now;
                x = px; y = py;
                return action;
            }
            long idle = now - moved;
            double dx = (px - x) / scale, dy = (py - y) / scale;
            double distance = Math.Sqrt(dx * dx + dy * dy);
            if (distance >= 0.9 || (distance > 0 && idle >= HoldMS)) {
                if (idle >= StopMS) {
                    stroke = 0;
                    lastRun = -1;
                    running = false;
                    trail.Clear();
                }
                chooseRest = true;
                if (!play.Held) {
                    stroke = Math.Min(16, stroke + distance);
                    if (!trail.Pending) trail.Add(now - Math.Min(idle, 16L), x / scale, y / scale);
                    trail.Add(now, px / scale, py / scale);
                }
                gesture = Gesture.None;
                x = px; y = py;
                bool wake = idle > 90;
                double dt = Math.Min(42L, Math.Max(4L, idle));
                double raw = Math.Min(4000.0, 1000 * distance / dt);
                speed = wake ? raw : speed * 0.72 + raw * 0.28;
                running = speed > (running ? 385 : 520);
                if (running) lastRun = now;

                // A reversal is deliberate. Do not average it with the old vector.
                double blend = wake || dx * vx + dy * vy <= 0 ? 1 : 0.48;
                vx = vx * (1 - blend) + dx / distance * blend;
                vy = vy * (1 - blend) + dy / distance * blend;
                double sector = (Math.Atan2(vy, vx) * (4 / Math.PI) + 8) % 8;
                double arc = (sector - target + 12) % 8 - 4;
                if (Math.Abs(arc) > 0.58) {
                    target = (int)Math.Floor(sector + 0.5) % 8;
                    int gap = Math.Abs(heading - target);
                    // A 45-degree correction follows immediately. Direction
                    // chatter cannot restart a pivot or interrupt catch-up.
                    if (Math.Min(gap, 8 - gap) >= 2 && released >= pivotStart &&
                        now - released >= 110 && (distance >= 1.8 || speed >= 90)) {
                        pivotStart = now;
                        capture = true;
                    }
                }
                if (wake) { phase = 0; nextTurn = 0; }
                phase = (phase + Math.Min(distance / (running ? 27.0 : 12.0), dt * 0.029)) % 8;
                moved = now;
                idle = 0;
            }
            if (heading != target && now >= nextTurn) {
                int delta = (target - heading + 8) % 8;
                heading = (heading + (delta <= 4 ? 1 : 7)) % 8;
                nextTurn = delta > 1 && delta < 7 ? now + 30 : 0;
            }
            // Advance even with a motionless mouse. A changing target may
            // redirect the turn but cannot pin the window for over 130 ms.
            if (released < pivotStart &&
                ((heading == target && now >= nextTurn) || now - pivotStart >= 130))
                released = Math.Min(now, pivotStart + 130);
            if (idle >= StopMS && trail.Pending) gesture = trail.Finish();
            if (Interacting(now)) {
                int t = (int)idle - StopMS;
                if (t >= 4800) return 20 * 8 + Math.Min(7, (t - 4800) / 300);
                if (gesture == Gesture.Dinner) return 23 * 8 + Dinner[t / 300];
                if (t < 1360) return 21 * 8 + t / 85 % 8;
                return 22 * 8 + Math.Min(7, (t - 1360) / 200);
            }
            if (idle >= 1500 && !play.Held) return RestFrame(idle);
            if (speed == 0 || heading != target || now < nextTurn || now == released) return 128 + heading;
            if (idle >= HoldMS && Settling(now)) return SlowdownFrame((int)idle - HoldMS);
            if (idle >= 85) return 128 + heading;
            return (heading + (running ? 8 : 0)) * 8 + (int)phase;
        }
    }

    // Match shared system HCURSOR values only. An application-defined
    // cursor, an unavailable resource or an ambiguous match always falls
    // back to ordinary movement. LoadCursorW owns the returned handles.
    internal sealed class Reactions {
        // Indexed by events.png row, in src/glyphs.rs ROLES order. Zero
        // represents a role without a current documented WinUser IDC_* ID.
        static readonly int[] Ids = {
            32512, 32649, 32513, 0, 32514, 32650, 32651, 32515, 0, 32646,
            0, 0, 32648, 0, 0, 0, 0, 32645, 32644, 32642, 32643, 0, 0,
            32516, 32672, 32671
        };
        readonly Dictionary<IntPtr, int> roles = new Dictionary<IntPtr, int>();
        readonly Func<int, IntPtr> load;
        int active;
        long began, refresh;
        public Reactions(Func<int, IntPtr> loader) { load = loader; }
        public void Invalidate() { refresh = 0; active = 0; }
        public int Frame(long now, IntPtr handle, long idle, bool interacting = false, bool settling = false) {
            if (now >= refresh) {
                roles.Clear();
                for (int row = 0; row < Ids.Length; ++row) {
                    if (Ids[row] == 0) continue;
                    IntPtr h = load(Ids[row]);
                    if (h != IntPtr.Zero) roles[h] = roles.ContainsKey(h) ? 0 : row;
                }
                refresh = now + 5000;
            }
            int role;
            if (!roles.TryGetValue(handle, out role)) role = 0;
            if (role != active) { active = role; began = now; }
            if (role == 0 || (interacting && role != 4 && role != 5)) return -1;
            return ActionFrame(role, now - began, idle, settling);
        }
        internal static int ActionFrame(int role, long elapsed, long idle, bool settling = false) {
            if (role == 4 || role == 5) return role * 8 + (int)(elapsed / 150 % 8);
            // Drag and resize gestures stay visible in motion. Other roles
            // become visible when the pets stop. All nonbusy roles can sleep.
            bool gesture = (role >= 9 && role <= 14) || (role >= 17 && role <= 20);
            if (role <= 0 || role >= Ids.Length || idle >= 8000 || (!gesture && (idle < 85 || settling)))
                return -1;
            return role * 8;
        }
    }

    internal static class Native {
        // One Generic Desktop / Mouse collection. INPUTSINK observes mouse
        // buttons without suppressing normal window messages or taking focus.
        [StructLayout(LayoutKind.Sequential)]
        struct RawDevice { public ushort page, usage; public uint flags; public IntPtr target; }
        [StructLayout(LayoutKind.Sequential)]
        internal struct RawHeader { public uint type, size; public IntPtr device, code; }
        [StructLayout(LayoutKind.Explicit, Size=24)]
        internal struct MouseData {
            [FieldOffset(4)] public ushort flags;
            [FieldOffset(6)] public short wheel;
        }
        [StructLayout(LayoutKind.Sequential)]
        internal struct MousePacket { public RawHeader header; public MouseData mouse; }
        static readonly uint HeaderBytes = (uint)Marshal.SizeOf(typeof(RawHeader));
        static readonly uint PacketBytes = (uint)Marshal.SizeOf(typeof(MousePacket));
        [DllImport("user32.dll", ExactSpelling=true)]
        static extern bool RegisterRawInputDevices(ref RawDevice device, uint count, uint size);
        [DllImport("user32.dll", ExactSpelling=true)]
        static extern uint GetRawInputData(IntPtr data, uint command, out MousePacket packet,
            ref uint size, uint headerSize);

        internal static bool Listen(IntPtr window) {
            RawDevice mouse = new RawDevice { page = 1, usage = 2, target = window,
                flags = window == IntPtr.Zero ? 1u : 0x100u }; // RIDEV_REMOVE / RIDEV_INPUTSINK
            try { return RegisterRawInputDevices(ref mouse, 1, (uint)Marshal.SizeOf(typeof(RawDevice))); }
            catch (EntryPointNotFoundException) { return false; }
        }
        internal static ushort Buttons(MousePacket packet, out short wheel) {
            wheel = 0;
            if (packet.header.type != 0 || packet.header.size != PacketBytes) return 0;
            ushort flags = (ushort)(packet.mouse.flags & 0x043f);
            if ((flags & MousePlay.Wheel) != 0) wheel = packet.mouse.wheel;
            return flags;
        }
        internal static bool ReadMouse(IntPtr raw, out ushort flags, out short wheel) {
            flags = 0; wheel = 0;
            MousePacket packet;
            uint bytes = PacketBytes;
            if (GetRawInputData(raw, 0x10000003, out packet, ref bytes, HeaderBytes) != PacketBytes)
                return false;
            flags = Buttons(packet, out wheel);
            return true;
        }

        [StructLayout(LayoutKind.Sequential)]
        internal struct CursorInfo {
            public int cbSize, flags;
            public IntPtr cursor;
            public Point position;
        }
        [StructLayout(LayoutKind.Sequential, Pack=1)]
        internal struct Blend { public byte op, flags, opacity, alpha; }
        [StructLayout(LayoutKind.Sequential)]
        internal struct BitmapInfo {
            public int size, width, height;
            public ushort planes, depth;
            public int compression, imageSize, xScale, yScale, used, important;
        }
        [DllImport("user32.dll", ExactSpelling=true)]
        internal static extern IntPtr LoadCursorW(IntPtr instance, IntPtr resource);
        [DllImport("user32.dll")] internal static extern bool GetCursorInfo(ref CursorInfo info);
        [DllImport("user32.dll")] internal static extern IntPtr SetThreadDpiAwarenessContext(IntPtr mode);
        [DllImport("user32.dll")] internal static extern bool SetProcessDPIAware();
        [DllImport("user32.dll")] internal static extern IntPtr MonitorFromPoint(Point pt, uint flags);
        [DllImport("shcore.dll")] internal static extern int GetDpiForMonitor(IntPtr monitor, int kind, out uint x, out uint y);
        [DllImport("user32.dll")] internal static extern bool ShowWindow(IntPtr window, int mode);
        [DllImport("user32.dll")] internal static extern bool PostMessage(IntPtr window, int message, IntPtr w, IntPtr l);
        [DllImport("user32.dll")] internal static extern bool SetWindowPos(IntPtr window, IntPtr after, int x, int y, int width, int height, uint flags);
        [DllImport("user32.dll", SetLastError=true)]
        internal static extern bool UpdateLayeredWindow(IntPtr window, IntPtr dest, ref Point pt, ref Size size,
            IntPtr source, ref Point origin, uint color, ref Blend blend, uint flags);
        [DllImport("gdi32.dll")] internal static extern IntPtr CreateCompatibleDC(IntPtr dc);
        [DllImport("gdi32.dll")] internal static extern bool DeleteDC(IntPtr dc);
        [DllImport("gdi32.dll")] internal static extern bool DeleteObject(IntPtr obj);
        [DllImport("gdi32.dll")] internal static extern IntPtr SelectObject(IntPtr dc, IntPtr obj);
        [DllImport("gdi32.dll")] internal static extern IntPtr CreateDIBSection(IntPtr dc, ref BitmapInfo info,
            uint usage, out IntPtr buffer, IntPtr section, uint offset);
        [DllImport("winmm.dll")] internal static extern uint timeBeginPeriod(uint rate);
        [DllImport("winmm.dll")] internal static extern uint timeEndPeriod(uint rate);
    }

    // One reusable premultiplied BGRA DIB, no colour-key halos on the fur.
    internal sealed class Surface : IDisposable {
        readonly IntPtr memory, bits, dib, previous;
        readonly Bitmap output;
        readonly Graphics graphics;
        public readonly int Side;
        public Surface(int side) {
            Side = side;
            memory = Native.CreateCompatibleDC(IntPtr.Zero);
            if (memory == IntPtr.Zero) throw new Win32Exception();
            try {
                Native.BitmapInfo info = new Native.BitmapInfo {
                    size=40, width=side, height=-side, planes=1, depth=32
                };
                dib = Native.CreateDIBSection(memory, ref info, 0, out bits, IntPtr.Zero, 0);
                if (dib == IntPtr.Zero || bits == IntPtr.Zero) throw new Win32Exception();
                previous = Native.SelectObject(memory, dib);
                if (previous == IntPtr.Zero) throw new Win32Exception();
                output = new Bitmap(side, side, side * 4, PixelFormat.Format32bppPArgb, bits);
                graphics = Graphics.FromImage(output);
                graphics.CompositingMode = CompositingMode.SourceCopy;
                graphics.InterpolationMode = InterpolationMode.HighQualityBicubic;
                graphics.PixelOffsetMode = PixelOffsetMode.Half;
            } catch { Dispose(); throw; }
        }
        public void Draw(IntPtr hwnd, Image atlas, int frame, Point pos) {
            graphics.Clear(Color.Transparent);
            graphics.DrawImage(atlas, new Rectangle(0,0,Side,Side),
                (frame % 8) * 128, (frame / 8) * 128, 128, 128, GraphicsUnit.Pixel);
            graphics.Flush(FlushIntention.Sync);
            Size size = new Size(Side,Side);
            Point origin = Point.Empty;
            Native.Blend blend = new Native.Blend { opacity=255, alpha=1 };
            if (!Native.UpdateLayeredWindow(hwnd, IntPtr.Zero, ref pos, ref size,
                    memory, ref origin, 0, ref blend, 2)) throw new Win32Exception();
        }
        public void Dispose() {
            if (graphics != null) graphics.Dispose();
            if (output != null) output.Dispose();
            if (previous != IntPtr.Zero) Native.SelectObject(memory, previous);
            if (dib != IntPtr.Zero) Native.DeleteObject(dib);
            Native.DeleteDC(memory);
        }
    }

    public sealed class Live : NativeWindow, IDisposable {
        const int TickMessage=0x8022, StopMessage=0x8023;
        const int CatRows = 44;
        readonly EventWaitHandle quit;
        readonly Bitmap atlas, eventAtlas;
        readonly Reactions reactions = new Reactions(id => Native.LoadCursorW(IntPtr.Zero, new IntPtr(id)));
        readonly Stopwatch clock = Stopwatch.StartNew();
        readonly Thread ticker;
        readonly NotifyIcon tray = new NotifyIcon();
        readonly ContextMenuStrip menu = new ContextMenuStrip();
        Motion state = new Motion();
        Surface surface;
        Point previous;
        IntPtr monitor;
        double scale = 1;
        volatile int delay = 12;
        int pending, frame = -1;
        bool paused, shown, highRate, flipX, flipY, listening;
        Rectangle area;
        Exception failure;

        Live(Bitmap sheet, Bitmap eventSheet, EventWaitHandle signal) {
            quit = signal;
            atlas = sheet;
            eventAtlas = eventSheet;
            // WS_EX_LAYERED | TRANSPARENT | TOOLWINDOW | NOACTIVATE | TOPMOST
            CreateHandle(new CreateParams {
                Caption="PawSprint Live", Style=unchecked((int)0x80000000),
                ExStyle=0x80000 | 0x20 | 0x80 | 0x8000000 | 0x8,
                X=0, Y=0, Width=1, Height=1
            });
            var toggle = new ToolStripMenuItem("暂停跟随");
            toggle.Click += delegate {
                paused = !paused;
                toggle.Text = paused ? "继续跟随" : "暂停跟随";
                SetMouseInput(!paused);
                if (paused) HidePets();
            };
            menu.Items.Add(toggle);
            menu.Items.Add("退出 PawSprint", null, delegate { quit.Set(); });
            tray.Icon = SystemIcons.Application;
            SetMouseInput(true);
            tray.ContextMenuStrip = menu;
            tray.Visible = true;
            IntPtr window = Handle;
            ticker = new Thread(new ThreadStart(delegate {
                // Never queue a backlog of motion; the UI samples the latest
                // cursor position itself. No keyboard or mouse hook is installed.
                while (!quit.WaitOne(delay)) {
                    if (Interlocked.Exchange(ref pending, 1) == 0)
                        Native.PostMessage(window, TickMessage, IntPtr.Zero, IntPtr.Zero);
                }
                Native.PostMessage(window, StopMessage, IntPtr.Zero, IntPtr.Zero);
            }));
            ticker.IsBackground = true;
            ticker.Start();
        }

        void SetMouseInput(bool enable) {
            if (!enable && listening) Native.Listen(IntPtr.Zero);
            listening = enable && Native.Listen(Handle);
            tray.Text = paused ? "PawSprint · 已暂停" : listening ?
                "PawSprint · 双猫跟随" : "PawSprint · 双猫跟随（无按键互动）";
        }
        void MouseInput(IntPtr raw) {
            ushort flags;
            short wheel;
            if (!Native.ReadMouse(raw, out flags, out wheel)) {
                // Do not retain a stuck drag if a release packet was lost.
                SetMouseInput(false);
                state = new Motion();
                return;
            }
            // Motion-only reports are handled by the regular sampling tick.
            if (flags != 0) Sample(flags, wheel);
        }
        void Pace(int ms) {
            delay = ms;
            if (ms <= 8 && !highRate) highRate = Native.timeBeginPeriod(1) == 0;
            if (ms > 8 && highRate) { Native.timeEndPeriod(1); highRate = false; }
        }
        void HidePets() {
            if (shown) {
                Native.ShowWindow(Handle, 0);
                state = new Motion();
                reactions.Invalidate();
                shown = false;
                frame = -1;
            }
            Pace(paused ? 180 : 50);
        }
        void LayoutFor(Point cursor) {
            IntPtr current = Native.MonitorFromPoint(cursor, 2);
            if (current == monitor && surface != null) return;
            monitor = current;
            flipX = flipY = false;
            area = Screen.FromPoint(cursor).Bounds;
            uint x, y;
            scale = Native.GetDpiForMonitor(current, 0, out x, out y) == 0 && x >= 48 ? x / 96.0 : 1;
            int side = (int)Math.Round(72 * scale);
            if (surface == null || surface.Side != side) {
                Surface replacement = new Surface(side);
                if (surface != null) surface.Dispose();
                surface = replacement;
                frame = -1;
            }
        }
        static int Offset(int value, int start, int end, int side, int gap, ref bool flip) {
            // Keep the active point clear and avoid oscillation at screen edges.
            if (value + gap + side > end) flip = true;
            else if (value + 2 * gap + side < end) flip = false;
            return Math.Max(start, Math.Min(end - side, flip ? value - gap - side : value + gap));
        }
        void Sample(ushort flags = 0, short wheel = 0) {
            Native.CursorInfo info = new Native.CursorInfo();
            info.cbSize = Marshal.SizeOf(typeof(Native.CursorInfo));
            if (paused || !Native.GetCursorInfo(ref info) || (info.flags & 1) == 0) {
                HidePets();
                return;
            }
            Point mouse = info.position;
            LayoutFor(mouse);
            long now = clock.ElapsedMilliseconds;
            int image = state.Update(now, mouse.X, mouse.Y, scale, flags, wheel);
            int gap = (int)Math.Round(8 * scale);
            Point pos = new Point(
                Offset(mouse.X, area.Left, area.Right, surface.Side, gap, ref flipX),
                Offset(mouse.Y, area.Top, area.Bottom, surface.Side, gap, ref flipY));
            int reaction = reactions.Frame(now, info.cursor, state.Idle(now), state.Interacting(now), state.Settling(now));
            // Continue sampling movement during a reaction. The action window
            // follows the real cursor immediately, even if it interrupts a pivot.
            if (reaction >= 0) state.FollowDuringEvent();
            else pos = state.Position(now, previous, pos);
            int key = reaction >= 0 ? CatRows * 8 + reaction : image;
            if (frame != key) {
                surface.Draw(Handle, reaction >= 0 ? eventAtlas : atlas, reaction >= 0 ? reaction : image, pos);
                frame = key;
            } else if (pos != previous) {
                // SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER
                Native.SetWindowPos(Handle, IntPtr.Zero, pos.X, pos.Y, 0, 0, 0x15);
            }
            previous = pos;
            if (!shown) {
                // HWND_TOPMOST, SWP_NOMOVE | NOSIZE | NOACTIVATE | SHOWWINDOW
                Native.SetWindowPos(Handle, new IntPtr(-1), 0, 0, 0, 0, 0x53);
                shown = true;
            }
            Pace(state.Idle(now) < 170 ? 6 : 18);
        }
        protected override void WndProc(ref Message m) {
            switch (m.Msg) {
                case 0x84: m.Result = new IntPtr(-1); return; // HTTRANSPARENT
                case 0x21: m.Result = new IntPtr(3); return;  // MA_NOACTIVATE
                case 0x1A: case 0x031A: reactions.Invalidate(); break; // Settings / theme
                case 0x7E: case 0x02E0: monitor = IntPtr.Zero; reactions.Invalidate(); break;
                case 0x00ff: // WM_INPUT: allow DefWindowProc to clean up.
                    if (listening && !paused) {
                        try { MouseInput(m.LParam); }
                        catch (EntryPointNotFoundException) { SetMouseInput(false); state = new Motion(); }
                        catch (Exception error) { failure = error; quit.Set(); }
                    }
                    break;
                case TickMessage:
                    Interlocked.Exchange(ref pending, 0);
                    try { Sample(); }
                    catch (Exception error) { failure = error; quit.Set(); }
                    return;
                case 0x10: case StopMessage:
                    Application.ExitThread();
                    return;
            }
            base.WndProc(ref m);
        }
        public void Dispose() {
            quit.Set();
            ticker.Join(500);
            if (listening) Native.Listen(IntPtr.Zero);
            Pace(180);
            tray.Visible = false;
            tray.Dispose();
            menu.Dispose();
            if (surface != null) surface.Dispose();
            DestroyHandle();
        }
        static Bitmap ReadAtlas(string path, int rows) {
            using (Bitmap png = new Bitmap(path)) {
                if (png.Size != new Size(1024, rows * 128))
                    throw new ArgumentException(System.IO.Path.GetFileName(path) + " 尺寸有误，请重新完整解压。");
                return png.Clone(new Rectangle(Point.Empty, png.Size), PixelFormat.Format32bppPArgb);
            }
        }
        public static void Run(string path, EventWaitHandle signal) {
            try { Native.SetThreadDpiAwarenessContext(new IntPtr(-4)); }
            catch (EntryPointNotFoundException) { Native.SetProcessDPIAware(); }
            Application.EnableVisualStyles();
            string eventPath = System.IO.Path.Combine(System.IO.Path.GetDirectoryName(path), "events.png");
            using (Bitmap copy = ReadAtlas(path, CatRows))
            using (Bitmap events = ReadAtlas(eventPath, 26))
            using (Live desktop = new Live(copy, events, signal)) {
                Application.Run();
                if (desktop.failure != null) throw desktop.failure;
            }
        }
    }
}
