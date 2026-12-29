/* PawSprint Live — executable with macOS /usr/bin/osascript -l JavaScript.
 * The pure functions below use the atlas's positive-down coordinate system.
 * Pointer motion and cursor images stay in memory. No screen capture.
 */
'use strict';

var SIDE = 72, GAP = 8, COLS = 8, ROWS = 44;
var active = null;

var TURN_MS = 24, CATCH_MS = 70;
var GRACE_MS=40, RUN_OUT_MS=460, SETTLE_MS=880, WALK_START_MS=356;
var PAW_STEPS=[0,72,154,248,356,479,620,780];

function initial(x, y, now) {
    return {x:x, y:y, time:now, lastMove:now, face:0, target:0,
            directed:false, pivot:null, nextPivot:0, fast:false,
            travel:0, lastRun:-Infinity, velocity:0, phase:0, last:16*8,
            trace:[], trimmed:false, gesture:null,
            idle:-1, previousIdle:-1, stops:0,
            buttons:0, left:null, firstClick:null, action:null};
}

// Retain a short, strictly bounded motion suffix. Detection runs once
// after a pause. The trace is cleared whether or not it was a gesture.
function record(m,x,y,now) {
    m.gesture=null;
    var path=m.trace;
    if (!path.length) path.push({x:m.x,y:m.y,t:m.time});
    path.push({x:x,y:y,t:now});
    while (path.length>192 || now-path[0].t>3000) { path.shift(); m.trimmed=true; }
}

function circle(path,trimmed) {
    var last=path[path.length-1];
    var left=last.x,right=left,top=last.y,bottom=top;
    // A short lead-in should not disqualify an otherwise complete loop.
    for (var i=path.length-2;i>=0;i--) {
        var p=path[i];
        left=Math.min(left,p.x); right=Math.max(right,p.x);
        top=Math.min(top,p.y); bottom=Math.max(bottom,p.y);
        var w=right-left,h=bottom-top;
        var d=Math.max(w,h);
        if (path.length-i<9 || last.t-p.t<300 || d<50 || Math.min(w,h)<0.64*d) continue;
        if (Math.hypot(p.x-last.x,p.y-last.y)>0.21*d) continue;
        // Check winding around the fitted centre, including both signs.
        // Reject corners, shortcuts across the centre and backtracking.
        var turn=0,travel=0,previous=0;
        for (var j=i;j<path.length;j++) {
            var x=2*(path[j].x-left)/w-1, y=2*(path[j].y-top)/h-1;
            var radius=x*x+y*y;
            if (radius<0.35 || radius>1.77) break;
            var angle=Math.atan2(y,x);
            if (j>i) {
                var delta=angle-previous;
                if (delta>Math.PI) delta-=2*Math.PI;
                if (delta< -Math.PI) delta+=2*Math.PI;
                if (Math.abs(delta)>1.15) break;
                turn+=delta; travel+=Math.abs(delta);
            }
            previous=angle;
        }
        if (j===path.length && Math.abs(turn)>=5.78 && Math.abs(turn)<=6.8 &&
            Math.abs(turn)>=0.86*travel) {
            // A very slow loop can leave an almost-closed 3-second suffix.
            if (trimmed && Math.round((last.t-p.t)*2*Math.PI/Math.abs(turn))>3000) continue;
            return true;
        }
    }
    return false;
}

function shake(path) {
    var last=path[path.length-1], start=last.x, peak=start;
    var lo=last.y,hi=lo,dir=0,legs=0,covered=0,yTravel=0,left=-Infinity,right=Infinity;
    // Work backwards from the pause, ignoring sub-7-point wobbles.
    for (var i=path.length-2;i>=0 && last.t-path[i].t<=1600;i--) {
        var x=path[i].x,y=path[i].y;
        lo=Math.min(lo,y); hi=Math.max(hi,y);
        yTravel+=Math.abs(path[i+1].y-y);
        if (!dir) {
            if (Math.abs(x-start)<7) continue;
            dir=x>start ? 1 : -1;
        }
        if ((x-peak)*dir>=0) peak=x;
        else if ((peak-x)*dir>=7) {
            if (Math.abs(peak-start)<32) return false;
            legs++;
            left=Math.max(left,Math.min(start,peak));
            right=Math.min(right,Math.max(start,peak));
            covered+=Math.abs(peak-start);
            start=peak; peak=x; dir=-dir;
        }
        var span=Math.abs(peak-start);
        if (legs===3 && span>=32 &&
            Math.min(right,Math.max(peak,start))-Math.max(left,Math.min(peak,start))>=14 &&
            hi-lo<=Math.max(14,0.1*(covered+span)) && yTravel<=0.6*(covered+span)) return true;
    }
    return false;
}

function settleDuration(m) {
    if (!(m.travel>=16)) return 0;
    return GRACE_MS+SETTLE_MS+(m.lastMove-m.lastRun<=220 ? RUN_OUT_MS : -WALK_START_MS);
}

// Use the final moving phase as an immutable origin so skipped timer
// callbacks cannot change the length or cadence of the run-out.
function settleCell(m,rest) {
    var duration=settleDuration(m);
    if (rest>=duration) return 16*COLS+m.face;
    var t=Math.max(0,rest-GRACE_MS);
    if (m.lastMove-m.lastRun<=220) {
        if (t<RUN_OUT_MS) {
            var phase=(m.phase+0.028*t-0.0000174*t*t)%COLS;
            return (8+m.face)*COLS+Math.floor(phase);
        }
        t-=RUN_OUT_MS;
    } else t+=WALK_START_MS;
    var col=PAW_STEPS.length-1;
    while (col>0 && t<PAW_STEPS[col]) col--;
    return (25+m.face)*COLS+col;
}

var MEAL=[0,1,2,3,4,3,5,6,5,3,4,5,6,7,7,7];
function chooseIdle(m) {
    // Make one choice per stop. Repeating the same approach cycles through
    // all four routines without changing course midway through a routine.
    var n=(m.face+Math.floor(m.velocity/200)+m.stops)%4;
    if (n===m.previousIdle) n=(n+1)%4;
    m.stops++;
    m.previousIdle=n;
    return n;
}

function idleCell(m,rest) {
    if (rest>=180 && m.trace.length) {
        m.gesture=circle(m.trace,m.trimmed) ? 'feed' : shake(m.trace) ? 'play' : null;
        m.trace.length=0;
        m.trimmed=false;
    }
    if (rest>=1500 && m.idle<0) m.idle=m.gesture ? 0 : chooseIdle(m);
    if (rest>=8000) {
        m.gesture=null;
        var sleep=rest-8000;
        var row=m.idle%2 ? 43 : 24;
        return row*8+(sleep<1260 ? Math.floor(sleep/210) : 6+Math.floor((sleep-1260)/900)%2);
    }
    if (m.gesture && rest<4980) {
        var t=rest-180;
        if (m.gesture==='feed') return 23*8+MEAL[Math.floor(t/300)];
        if (t<1360) return 21*8+Math.floor(t/85)%8;
        return 22*8+Math.min(7,Math.floor((t-1360)/200));
    }
    if (rest<1500) return settleCell(m,rest);
    if (m.idle>0) {
        var elapsed=rest-1500, step=Math.floor(elapsed/190);
        if (step<15) return (39+m.idle)*8+Math.min(step,14-step);
        elapsed-=15*190;
        if (m.idle===1) return 18*8+Math.min(7,Math.floor(elapsed/210));
        if (m.idle===2) return 17*8+Math.min(7,Math.floor(elapsed/95));
        return 20*8+Math.min(7,Math.floor(elapsed/300));
    }
    if (rest<2500) return 17*8+Math.min(7,Math.floor((rest-1500)/95));
    return 20*8+Math.min(7,Math.floor((rest-(m.gesture ? 4980 : 2500))/300));
}

// Poll only the three button bits. A scroll notification contributes one
// signed direction, never an event queue. A drag remains latched until up.
function inputCell(m,x,y,now,buttons,wheel) {
    var down=buttons & ~m.buttons;
    m.buttons=buttons;
    if (m.firstClick && now-m.firstClick.t>320) m.firstClick=null;
    if (!(buttons&1)) {
        m.left=null;
        if (m.action && m.action.row===39) m.action=null;
    }
    if (down&1) m.left={x:x,y:y,t:now};
    if (m.left && m.left.drag===undefined && Math.hypot(x-m.left.x,y-m.left.y)>=6) {
        m.left.drag=now;
        m.action={row:39,start:now};
        m.firstClick=null;
    }
    if (m.left && m.left.drag!==undefined) {
        return 39*8+Math.floor((now-m.left.drag)/75)%8;
    }
    if (down) {
        var row=down&1 ? 33 : down&2 ? 34 : 35;
        if (row===33 && m.firstClick && Math.hypot(x-m.firstClick.x,y-m.firstClick.y)<=8)
            row=38;
        m.firstClick=row===33 ? m.left : null;
        var ms=row===33 || row===34 ? 75 : 95;
        m.action={row:row,start:now,end:now+ms*8,ms:ms,x:x,y:y};
    } else if (wheel) {
        m.firstClick=null;
        var dir=wheel>0 ? 36 : 37;
        if (!m.action || m.action.row!==dir || now>=m.action.end)
            m.action={row:dir,start:now,ms:65};
        m.action.end=now+65*8;
    }
    var a=m.action;
    if (!a) return -1;
    if (now>=a.end || (a.x!==undefined && Math.hypot(x-a.x,y-a.y)>6)) {
        m.action=null;
        return -1;
    }
    return a.row*8+Math.floor((now-a.start)/a.ms)%8;
}

function update(m,x,y,now,buttons,wheel) {
    buttons=buttons&7;
    var dx = x-m.x, dy = y-m.y;
    var dt = Math.max(1, Math.min(now-m.time, 100));
    var distance = Math.sqrt(dx*dx + dy*dy);
    var rest = Math.round(now-m.lastMove);
    var handling=buttons || m.buttons || wheel;
    var input=inputCell(m,x,y,now,buttons,wheel);
    if (handling || input>=0) {
        // A click takes over immediately, even during a turn or meal. Ignore
        // the whole drag path including the sample on which it was released.
        m.gesture=null; m.trace.length=0; m.trimmed=false;
        m.travel=0; m.lastRun=-Infinity; m.fast=false;
        m.pivot=null; m.nextPivot=0; m.face=m.target;
        m.idle=-1;
        if (handling || distance>=0.01) m.lastMove=now;
        m.last=16*8+m.face;
        if (input>=0 || distance<0.01 || !buttons) {
            m.x=x; m.y=y; m.time=now;
            return input>=0 ? input : m.last;
        }
    }
    if (distance>=0.01 && !handling) record(m,x,y,now);
    m.x=x; m.y=y; m.time=now;

    if (m.pivot && now >= m.pivot.end) m.pivot=null;
    if (distance >= 0.01) {
        m.idle=-1;
        if (rest>=180) {
            m.travel=0;
            m.lastRun=-Infinity;
        }
        m.travel+=distance;
        m.lastMove=now;
        var speed = distance*1000/dt;
        if (!m.directed || rest >= 80) {
            m.velocity=speed;
            m.phase=0;
        } else {
            m.velocity += (speed-m.velocity) * (1-Math.exp(-dt/48));
        }
        m.fast = m.velocity > (m.fast ? 445 : 530);
        if (m.fast) m.lastRun=now;
        var angle = Math.atan2(dy, dx)*4/Math.PI;
        var delta = (angle-m.target+20)%8-4;
        if (!m.directed || Math.abs(delta) > 0.61)
            m.target = (Math.round(angle)+8)%8;
        var steps = (m.target-m.face+8)%8;
        if (steps>4) steps-=8;
        // Adjacent directions track the pointer directly. A hard reversal
        // has a fixed deadline, unaffected by jitter or a stream of reversals.
        if (m.directed && Math.abs(steps)>=2 && !m.pivot && now>=m.nextPivot) {
            var release=now+Math.abs(steps)*TURN_MS;
            m.pivot={start:now,release:release,end:release+CATCH_MS,
                     from:m.face,sign:steps>0 ? 1 : -1,anchor:null};
            m.nextPivot=m.pivot.end+60;
        }
        m.directed=true;
    }

    // Advance the turn by elapsed time, even if no mouse sample has changed.
    if (m.pivot && now < m.pivot.release) {
        var stage=1+Math.floor((now-m.pivot.start)/TURN_MS);
        m.face=(m.pivot.from+stage*m.pivot.sign+8)%8;
        return m.last=16*8+m.face;
    }
    m.face=m.target;
    if (distance < 0.01) {
        // One small grace interval bridges unsynchronised device samples.
        if (rest < GRACE_MS && m.directed) return m.last;
        m.fast=false;
        return m.last=idleCell(m,rest);
    }

    var fps = m.fast ? Math.min(32, 18+m.velocity/105)
                     : Math.min(18, 5+m.velocity/40);
    m.phase = (m.phase + dt*fps/1000)%8;
    return m.last = (m.face + (m.fast ? 8 : 0))*8 + Math.floor(m.phase);
}

// Pin the panel itself, not the system cursor. Ease towards the latest
// desired window origin from one fixed anchor so recovery takes exactly
// CATCH_MS even if the pointer keeps moving during the catch-up.
function follow(pivot, previous, desired, now) {
    if (!pivot || !previous || now >= pivot.end) return desired;
    if (!pivot.anchor) pivot.anchor=previous;
    if (now < pivot.release) return pivot.anchor;
    var t=(now-pivot.release)/CATCH_MS;
    var weight=1-(1-t)*(1-t);
    return {x:Math.round(pivot.anchor.x+(desired.x-pivot.anchor.x)*weight),
            y:Math.round(pivot.anchor.y+(desired.y-pivot.anchor.y)*weight),
            right:desired.right,down:desired.down};
}

function contains(r, x, y) {
    return r && x >= r.x && y >= r.y && x < r.x+r.w && y < r.y+r.h;
}

function position(screen, x, y, previous) {
    // Cocoa places the origin at the bottom left. Preserve the side near
    // a display edge to keep the cats from bouncing between two corners.
    var right = previous ? previous.right : true;
    var down = previous ? previous.down : true;
    var rx = screen.x+screen.w-x, by = y-screen.y;
    if (rx < SIDE+GAP) right=false;
    if (rx >= SIDE+GAP+18 || x-screen.x < SIDE+GAP) right=true;
    if (by < SIDE+GAP) down=false;
    if (by >= SIDE+GAP+18 || screen.y+screen.h-y < SIDE+GAP) down=true;
    return {x:Math.round(x+(right ? GAP : -SIDE-GAP)),
            y:Math.round(y+(down ? -SIDE-GAP : GAP)),
            right:right, down:down};
}

function currentScreen(x, y) {
    var screens = $.NSScreen.screens;
    for (var i=0; i<screens.count; ++i) {
        var frame=screens.objectAtIndex(i).frame;
        var rect={x:frame.origin.x, y:frame.origin.y,
                  w:frame.size.width, h:frame.size.height};
        if (contains(rect,x,y)) return rect;
    }
    return null;
}

// NSCursor.currentSystemCursor returns an image and hot spot, not a role.
// It is deprecated and may be absent. Match only our own cape or exact
// AppKit references. Neither a long pause nor a custom cursor implies wait.
var EVENT_ROWS=26;
var SYSTEM_ROLES={
    arrowCursor:0, pointingHandCursor:1, IBeamCursor:2, IBeamCursorForVerticalLayout:3,
    crosshairCursor:7, openHandCursor:10, closedHandCursor:11,
    operationNotAllowedCursor:12, dragCopyCursor:13, dragLinkCursor:14,
    zoomInCursor:15, zoomOutCursor:16, resizeUpDownCursor:17, rowResizeCursor:17,
    resizeUpCursor:17, resizeDownCursor:17, resizeLeftRightCursor:18,
    columnResizeCursor:18, resizeLeftCursor:18, resizeRightCursor:18, contextualMenuCursor:21
};
var CAPE_ROLES=['coregraphics.Arrow','cursor.13','coregraphics.IBeam','cursor.26',
    'coregraphics.Wait','cursor.4','cursor.40','cursor.7','cursor.20','coregraphics.Move',
    'cursor.12','cursor.11','cursor.3','cursor.5','cursor.2','cursor.42','cursor.43',
    'cursor.21','cursor.17','cursor.33','cursor.29','coregraphics.ArrowCtx'];

function key(w,h,hot) {
    return [w,h,hot.x,hot.y].join('/');
}

function pixels(image,source,w,h) {
    // Render only the supplied cursor bitmap on a blank offscreen image.
    // Flattening removes differences between multi-resolution NSImage
    // containers. Compare the complete result, including transparency.
    var copy=$.NSImage.alloc.initWithSize($.NSMakeSize(w,h));
    copy.lockFocus;
    try {
        image.drawInRectFromRectOperationFraction($.NSMakeRect(0,0,w,h),source,1,1);
    } finally { copy.unlockFocus; }
    return copy.TIFFRepresentation;
}

function readCursor(cursor,table,role) {
    if (!cursor || cursor.isNil()) return 0;
    var image=cursor.image;
    if (!image || image.isNil() || !image.isValid) return 0;
    var s=image.size, w=s.width, h=s.height;
    if (!(w>0 && h>0 && w<=128 && h<=128)) return 0;
    var idx=key(w,h,cursor.hotSpot);
    if (role===undefined && !table[idx]) return 0;
    var data=pixels(image,$.NSMakeRect(0,0,w,h),w,h);
    if (role===undefined) return exactRole(table[idx],data);
    if (!table[idx]) table[idx]=[];
    table[idx].push({role:role,data:data});
}

function exactRole(list,data) {
    if (!list || !data || data.isNil() || !data.length) return 0;
    var match=-1;
    for (var i=0;i<list.length;i++) {
        if (!data.isEqualToData(list[i].data)) continue;
        if (match>=0 && match!==list[i].role) return 0;
        match=list[i].role;
    }
    return Math.max(0,match);
}

function catalog(path) {
    var table=Object.create(null);
    Object.keys(SYSTEM_ROLES).forEach(function(name) {
        try { readCursor($.NSCursor[name],table,SYSTEM_ROLES[name]); }
        catch (_) { /* Optional selectors differ by macOS version. */ }
    });
    var entries;
    try {
        entries=$.NSDictionary.dictionaryWithContentsOfFile(path+'/../PawSprint.cape')
                              .objectForKey('Cursors');
        if (!entries || entries.isNil()) return table;
    } catch (_) { return table; }
    CAPE_ROLES.forEach(function(name,role) {
        try {
            var item=entries.objectForKey('com.apple.'+name);
            if (!item || item.isNil()) return;
            var n=item.objectForKey('FrameCount').integerValue;
            var w=item.objectForKey('PointsWide').integerValue;
            var h=item.objectForKey('PointsHigh').integerValue;
            if (w!==48 || h!==48 || n<1 || n>24) return;
            var hot={x:item.objectForKey('HotSpotX').doubleValue,
                     y:item.objectForKey('HotSpotY').doubleValue};
            var idx=key(w,h,hot);
            var reps=item.objectForKey('Representations');
            for (var j=0; j<Math.min(2,reps.count); j++) {
                var image=$.NSImage.alloc.initWithData(reps.objectAtIndex(j));
                if (image.isNil() || !image.isValid) continue;
                var side=image.size.width;
                if (!(side===48 || side===96) || image.size.height!==side*n) continue;
                for (var i=0; i<n; i++) {
                    var rect=$.NSMakeRect(0,side*i,side,side);
                    var data=pixels(image,rect,w,h);
                    if (!table[idx]) table[idx]=[];
                    table[idx].push({role:role,data:data});
                }
            }
        } catch (_) { /* Missing roles cannot be matched. */ }
    });
    return table;
}

function eventCell(role,elapsed,idle,normal,gesture,settle) {
    if (role===4 || role===5)
        return (ROWS+role)*COLS + Math.floor(elapsed/150)%COLS;
    if (normal>=33*COLS && normal<40*COLS) return normal;
    if (gesture && idle>=180 && idle<8000) return normal;
    var drag=(role>=9 && role<=14) || (role>=17 && role<=20);
    if (role>0 && role<EVENT_ROWS && idle<8000 && (drag || idle>=Math.max(85,settle||0)))
        return (ROWS+role)*COLS;
    return normal;
}

function roleFrame(now,k) {
    if (!active.events) return k;
    if (now>=active.checkAt) {
        active.checkAt=now+100;
        var role=0;
        try {
            role=readCursor($.NSCursor.currentSystemCursor,active.catalog);
        } catch (_) { active.checkAt=now+2000; }
        if (role!==active.role) {
            active.role=role;
            active.roleSince=now;
        }
    }
    var motion=active.motion;
    var settle=settleDuration(motion);
    if (motion.pivot) settle=Math.max(settle,motion.pivot.release-motion.lastMove);
    return eventCell(active.role,now-active.roleSince,Math.round(now-motion.lastMove),
                     k,motion.gesture,settle);
}

function watchWheel() {
    // The global monitor receives copies only. Use exclusively the scroll
    // wheel bit (NSEventTypeScrollWheel = 22), even on older SDKs.
    active.wheel=0;
    active.onWheel=function(event) {
        try {
            var dy=event.scrollingDeltaY;
            if (!dy) return;
            if (event.isDirectionInvertedFromDevice) dy=-dy;
            active.wheel=dy>0 ? 1 : -1;
        } catch (_) { /* Event unavailable. Keep following the pointer. */ }
    };
    try {
        active.monitor=$.NSEvent.addGlobalMonitorForEventsMatchingMaskHandler(
            1<<22,active.onWheel);
    } catch (_) { active.monitor=null; }
}

function tick() {
    var p=$.NSEvent.mouseLocation;
    var now=$.NSProcessInfo.processInfo.systemUptime*1000;
    if (!active.motion) active.motion=initial(p.x,-p.y,now);
    var buttons=0;
    try { buttons=$.NSEvent.pressedMouseButtons&7; } catch (_) {}
    var wheel=active.wheel;
    active.wheel=0;
    var k=roleFrame(now,update(active.motion,p.x,-p.y,now,buttons,wheel));
    if (!contains(active.screen,p.x,p.y) || now >= active.refresh) {
        active.screen=currentScreen(p.x,p.y);
        active.refresh=now+2000;
    }
    if (!active.screen) return;
    var desired=position(active.screen,p.x,p.y,active.loc);
    var loc=follow(active.motion.pivot,active.loc,desired,now);
    if (!active.loc || active.loc.x !== loc.x || active.loc.y !== loc.y) {
        active.panel.setFrameOrigin($.NSMakePoint(loc.x,loc.y));
        active.loc=loc;
    }
    if (active.cell !== k) {
        // Shift the preloaded image in a clipped NSView. The first PNG row
        // is at the top, whereas the NSView coordinate origin is at the bottom.
        var event=k>=ROWS*COLS;
        var view=event ? active.events : active.image;
        var row=Math.floor(k/COLS)-(event ? ROWS : 0);
        view.setFrameOrigin($.NSMakePoint(
            -(k%COLS)*SIDE, (row+1-(event ? EVENT_ROWS : ROWS))*SIDE));
        if (active.events) {
            active.image.hidden=event;
            active.events.hidden=!event;
        }
        active.cell=k;
    }
}

function run(argv) {
    ObjC.import('Cocoa');
    ObjC.import('QuartzCore');
    var center=$.NSDistributedNotificationCenter.defaultCenter;
    var signal=$('io.pawsprint.live.stop.v1');
    if (argv[0]==='stop') {
        center.postNotificationNameObjectUserInfoDeliverImmediately(signal,$(),$(),true);
        return;
    }
    if (argv[0]!=='start' || !argv[1]) throw new Error('请运行启动.command');
    var app=$.NSApplication.sharedApplication;
    app.setActivationPolicy($.NSApplicationActivationPolicyAccessory);
    var atlas=$.NSImage.alloc.initWithContentsOfFile(argv[1]+'/cats.png');
    if (atlas.isNil() || !atlas.isValid ||
        atlas.size.width*ROWS !== atlas.size.height*COLS)
        throw new Error('缺少完整的 cats.png，或图集格式不匹配。请重新解压安装包。');
    var bounds=$.NSMakeRect(0,0,SIDE,SIDE);
    var panel=$.NSPanel.alloc.initWithContentRectStyleMaskBackingDefer(
        bounds, $.NSWindowStyleMaskNonactivatingPanel, $.NSBackingStoreBuffered, false);
    panel.opaque=false;
    panel.backgroundColor=$.NSColor.clearColor;
    panel.hasShadow=false;
    panel.hidesOnDeactivate=false;
    panel.ignoresMouseEvents=true;
    panel.level=$.NSStatusWindowLevel;
    panel.collectionBehavior=$.NSWindowCollectionBehaviorCanJoinAllSpaces |
                             $.NSWindowCollectionBehaviorStationary |
                             $.NSWindowCollectionBehaviorFullScreenAuxiliary;
    var clip=$.NSView.alloc.initWithFrame(bounds);
    clip.wantsLayer=true;
    clip.layer.masksToBounds=true;
    panel.contentView=clip;
    var image=$.NSImageView.alloc.initWithFrame($.NSMakeRect(0,0,COLS*SIDE,ROWS*SIDE));
    image.imageScaling=$.NSImageScaleAxesIndependently;
    image.image=atlas;
    image.wantsLayer=true;
    clip.addSubview(image);

    var status=$.NSStatusBar.systemStatusBar.statusItemWithLength($.NSVariableStatusItemLength);
    status.button.title='🐾';
    status.button.toolTip='PawSprint';
    var menu=$.NSMenu.alloc.initWithTitle('PawSprint');
    var quit=menu.addItemWithTitleActionKeyEquivalent('退出 PawSprint','terminate:','');
    quit.target=app;
    status.menu=menu;
    active={panel:panel,image:image,atlas:atlas,status:status,cell:-1};
    // Auxiliary events are optional. Never interrupt normal movement if
    // the cursor API, auxiliary files or a particular selector is absent.
    try {
        var sheet=$.NSImage.alloc.initWithContentsOfFile(argv[1]+'/events.png');
        if (!sheet.isNil() && sheet.isValid && sheet.size.width===COLS*128 &&
            sheet.size.height===EVENT_ROWS*128) {
            active.catalog=catalog(argv[1]);
            var events=$.NSImageView.alloc.initWithFrame($.NSMakeRect(0,0,COLS*SIDE,EVENT_ROWS*SIDE));
            events.imageScaling=$.NSImageScaleAxesIndependently;
            events.image=sheet;
            events.hidden=true;
            events.wantsLayer=true;
            clip.addSubview(events);
            active.role=0;
            active.roleSince=0;
            active.checkAt=0;
            active.events=events;
        }
    } catch (_) { active.events=null; }
    ObjC.registerSubclass({
        name:'PawSprintLiveTimer',
        superclass:'NSObject',
        methods:{'step:':{types:['void',['id']],implementation:function(sender){tick();}}}
    });
    active.handler=$.PawSprintLiveTimer.alloc.init;
    watchWheel();
    tick();
    // Only an already running helper will receive this signal.
    center.postNotificationNameObjectUserInfoDeliverImmediately(signal,$(),$(),true);
    center.addObserverSelectorNameObject(app,'terminate:',signal,$());
    active.timer=$.NSTimer.scheduledTimerWithTimeIntervalTargetSelectorUserInfoRepeats(
        1/60,active.handler,'step:',$(),true);
    panel.orderFrontRegardless;
    try { app.run; }
    finally {
        if (active.monitor) {
            try { $.NSEvent.removeMonitor(active.monitor); } catch (_) {}
        }
    }
}
