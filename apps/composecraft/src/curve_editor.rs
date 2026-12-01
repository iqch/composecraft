use composition_core::{AnimSpline, Graph, NodeId, NodeOp};
use composecraft_automation::ProjectSettings;
use eframe::egui::{self, Color32, Pos2, Sense, Stroke, Vec2};
use std::collections::HashSet;

type CurveKey = (NodeId, usize);

struct Drag {
    key: CurveKey,
    index: usize,
    origin: [f64; 2],
    points: Vec<[f64; 2]>,
    before: bool,
    after: bool,
}

#[derive(Default)]
pub(crate) struct CurveEditor {
    visible: HashSet<CurveKey>,
    active: Option<CurveKey>,
    selected: Option<usize>,
    range: Option<[f64; 4]>,
    dragging: Option<Drag>,
    dragging_time: bool,
    rename: Option<(CurveKey, String)>,
    scope: String,
}

fn move_points(points: &[[f64; 2]], index: usize, delta: [f64; 2], before: bool, after: bool) -> Vec<[f64; 2]> {
    if index >= points.len() || !delta.iter().all(|v| v.is_finite()) { return points.to_vec(); }
    let first = if before { 0 } else { index };
    let last = if after { points.len()-1 } else { index };
    let mut dx = delta[0];
    if first > 0 {
        let gap = points[first][0]-points[first-1][0];
        dx = dx.max(-gap + (gap*0.001).min(1e-6));
    }
    if last+1 < points.len() {
        let gap = points[last+1][0]-points[last][0];
        dx = dx.min(gap - (gap*0.001).min(1e-6));
    }
    let mut next = points.to_vec();
    for p in &mut next[first..=last] { p[0] += dx; p[1] += delta[1]; }
    if next.iter().flatten().all(|v| v.is_finite()) && next.windows(2).all(|p| p[0][0]<p[1][0]) { next } else { points.to_vec() }
}

fn key_at_time(spline: &mut AnimSpline, time: f64) -> Option<usize> {
    if !time.is_finite() { return None; }
    if let Some(i)=spline.points.iter().position(|p| p[0]==time) { return Some(i); }
    if spline.points.len()>=8192 { return None; }
    let index=spline.points.partition_point(|p| p[0]<time);
    let value = spline.evaluate(time);
    spline.points.insert(index,[time,value]);
    Some(index)
}

fn segment_distance(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab=b-a;
    let len2=ab.length_sq();
    if len2<=f32::EPSILON {return p.distance(a);}
    p.distance(a+ab*((p-a).dot(ab)/len2).clamp(0.0,1.0))
}

fn insert_key_at(spline: &mut AnimSpline, p: [f64; 2]) -> Option<usize> {
    if !p.iter().all(|v|v.is_finite()) {return None;}
    let i=spline.points.partition_point(|key|key[0]<p[0]);
    if spline.points.get(i).is_some_and(|key|key[0]==p[0]) {return Some(i);}
    if spline.points.len()>=8192 {return None;}
    spline.points.insert(i,p);
    Some(i)
}

fn scrub_time(time: f64, timeline: [f64; 2], snap: bool) -> f64 {
    let time=if snap {time.round()} else {time};
    time.clamp(timeline[0],timeline[1])
}

fn changed_op(graph: &Graph, key: CurveKey, spline: AnimSpline) -> Option<(NodeId, NodeOp)> {
    if !spline.valid() { return None; }
    let mut op=graph.node(key.0)?.op.clone();
    if let NodeOp::AnimCurve { splines, .. }=&mut op {
        if splines.iter().enumerate().any(|(i,s)| i!=key.1 && s.name==spline.name) { return None; }
        let dst=splines.get_mut(key.1)?;
        if *dst==spline { return None; }
        *dst=spline;
        return Some((key.0,op));
    }
    None
}

fn spline_at(graph: &Graph, key: CurveKey) -> Option<&AnimSpline> {
    match &graph.node(key.0)?.op { NodeOp::AnimCurve { splines, .. }=>splines.get(key.1), _=>None }
}

fn frame_splines<'a>(splines: impl IntoIterator<Item = &'a AnimSpline>) -> Option<[f64; 4]> {
    let mut bounds = [f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY];
    for spline in splines {
        for [x, y] in &spline.points {
            if !x.is_finite() || !y.is_finite() { continue; }
            bounds[0] = bounds[0].min(*x);
            bounds[1] = bounds[1].max(*x);
            bounds[2] = bounds[2].min(*y);
            bounds[3] = bounds[3].max(*y);
        }
        if let (Some(first), Some(last)) = (spline.points.first(), spline.points.last()) {
            for sample in 0..=256 {
                let x = first[0] + (last[0] - first[0]) * f64::from(sample) / 256.0;
                let y = spline.evaluate(x);
                if y.is_finite() { bounds[2] = bounds[2].min(y); bounds[3] = bounds[3].max(y); }
            }
        }
    }
    if !bounds.iter().all(|value| value.is_finite()) { return None; }
    let x_span = (bounds[1] - bounds[0]).max(1.0);
    let y_span = (bounds[3] - bounds[2]).max(0.1);
    let range = [bounds[0] - x_span * 0.07, bounds[1] + x_span * 0.07, bounds[2] - y_span * 0.10, bounds[3] + y_span * 0.10];
    range.iter().all(|value| value.is_finite()).then_some(range)
}

fn frame_checked_splines<'a>(splines: impl IntoIterator<Item = (CurveKey, &'a AnimSpline)>, checked: &HashSet<CurveKey>) -> Option<[f64; 4]> {
    frame_splines(splines.into_iter().filter_map(|(key, spline)| checked.contains(&key).then_some(spline)))
}

impl CurveEditor {
    pub(crate) fn set_scope(&mut self, scope: String) {
        if self.scope!=scope { self.visible.clear(); self.active=None; self.selected=None; self.dragging=None; self.dragging_time=false; self.rename=None; self.scope=scope; }
    }
    pub(crate) fn spline_removed(&mut self, node: NodeId, index: usize) {
        let remap=|key:CurveKey| if key.0!=node || key.1<index {Some(key)} else if key.1==index {None} else {Some((node,key.1-1))};
        self.visible=self.visible.iter().copied().filter_map(remap).collect();
        self.active=self.active.and_then(remap);
        if self.active.is_none() {self.selected=None;}
        self.dragging=None; self.rename=None;
    }
    fn activate(&mut self, key: CurveKey) {
        self.visible.insert(key);
        if self.active!=Some(key) {self.active=Some(key);self.selected=None;self.dragging=None;}
    }
    pub(crate) fn show(&mut self, ui: &mut egui::Ui, graph: &Graph, settings: &ProjectSettings, playhead: &mut f64, width: f32, height: f32) -> Option<(NodeId, NodeOp)> {
        let timeline=[f64::from(settings.first_frame),f64::from(settings.last_frame).max(f64::from(settings.first_frame)+1.0)];
        let mut changed=None;
        let mut time=*playhead;
        let curves:Vec<_>=graph.nodes().iter().filter_map(|node| if let NodeOp::AnimCurve {splines,..}=&node.op {Some((node,splines))} else {None}).collect();
        let keys:HashSet<_>=curves.iter().flat_map(|(n,ss)| (0..ss.len()).map(move |i|(n.id,i))).collect();
        self.visible.retain(|key|keys.contains(key));
        if self.active.is_some_and(|key|!keys.contains(&key)) {self.active=None;self.selected=None;self.dragging=None;}
        let ctx = ui.ctx();
        if !ctx.egui_wants_keyboard_input() && self.rename.is_none() {
            let (frame_checked, frame_active) = ctx.input(|input| {
                let modifiers = input.modifiers;
                let plain = !modifiers.ctrl && !modifiers.command && !modifiers.alt && !modifiers.shift;
                (plain && input.key_pressed(egui::Key::A), plain && input.key_pressed(egui::Key::F))
            });
            if frame_checked {
                let selected = curves.iter().flat_map(|(node, splines)| splines.iter().enumerate().map(move |(index, spline)| ((node.id, index), spline)));
                if let Some(range) = frame_checked_splines(selected, &self.visible) { self.range = Some(range); }
            } else if frame_active {
                if let Some(range) = self.active.and_then(|key| spline_at(graph, key)).and_then(|spline| frame_splines(std::iter::once(spline))) { self.range = Some(range); }
            }
        }
        ui.horizontal_top(|ui| {
            let left=(width*0.25).clamp(110.0,240.0);
            ui.allocate_ui_with_layout(Vec2::new(left,height),egui::Layout::top_down(egui::Align::Min),|ui| {
                if ui.small_button("Frame timeline").clicked() { self.range=Some([timeline[0],timeline[1],-1.0,1.0]); }
                ui.weak("A: Frame checked  F: Frame active");
                egui::ScrollArea::vertical().max_height((height-30.0).max(40.0)).show(ui,|ui| {
                    for (node,splines) in &curves {
                        egui::CollapsingHeader::new(&node.name).id_salt(("anim-tree",node.id)).default_open(true).show(ui,|ui| {
                            for (index,spline) in splines.iter().enumerate() {
                                let key=(node.id,index);
                                ui.horizontal(|ui| {
                                    let mut shown=self.visible.contains(&key);
                                    if ui.checkbox(&mut shown,"").changed() {
                                        if shown {self.visible.insert(key);} else {self.visible.remove(&key);if self.active==Some(key) {self.active=None;self.selected=None;self.dragging=None;}}
                                    }
                                    let c=Color32::from_rgb(spline.color[0],spline.color[1],spline.color[2]);
                                    if let Some((renaming,text))=&mut self.rename {
                                        if *renaming==key {
                                            let response=ui.text_edit_singleline(text);
                                            if !response.has_focus() && !response.lost_focus() {response.request_focus();}
                                            let enter=ui.ctx().input(|i|i.key_pressed(egui::Key::Enter));
                                            let escape=ui.ctx().input(|i|i.key_pressed(egui::Key::Escape));
                                            if enter || response.lost_focus() || escape {
                                                if !escape {let mut next=spline.clone();next.name=text.trim().to_owned();if let Some(op)=changed_op(graph,key,next){changed=Some(op);}}
                                                self.rename=None;
                                            }
                                            return;
                                        }
                                    }
                                    let galley=ui.painter().layout_no_wrap(spline.name.clone(),egui::TextStyle::Body.resolve(ui.style()),c);
                                    let (rect,response)=ui.allocate_exact_size(galley.size()+Vec2::new(8.0,4.0),Sense::click());
                                    if self.active==Some(key){
                                        ui.painter().rect_stroke(rect,egui::CornerRadius::same(3),Stroke::new(2.0,Color32::WHITE),egui::StrokeKind::Inside);
                                    }
                                    ui.painter().galley(rect.center()-galley.size()*0.5,galley,c);
                                    if response.clicked() {self.activate(key);}
                                    if response.double_clicked() {self.rename=Some((key,spline.name.clone()));}
                                });
                            }
                        });
                    }
                });
            });
            ui.separator();
            let right=ui.available_width().max(60.0);
            ui.allocate_ui_with_layout(Vec2::new(right,height),egui::Layout::top_down(egui::Align::Min),|ui| {
                // One selected key is edited numerically, independently of the visible curves.
                ui.horizontal(|ui| {
                    if let Some(key)=self.active {
                        if let Some(spline)=spline_at(graph,key) {
                            if self.selected.is_some_and(|i|i>=spline.points.len()) {self.selected=None;}
                            if ui.add_enabled(!spline.points.is_empty(),egui::Button::new("<")).clicked() {self.selected=Some(self.selected.map_or(0,|i|i.saturating_sub(1)));}
                            if ui.add_enabled(!spline.points.is_empty(),egui::Button::new(">")).clicked() {self.selected=Some(self.selected.map_or(0,|i|(i+1).min(spline.points.len().saturating_sub(1))));}
                            if let Some(i)=self.selected {
                                let old=spline.points[i];let mut p=old;
                                ui.label("Frame"); let a=ui.add(egui::DragValue::new(&mut p[0]).speed(0.1)).changed();
                                ui.label("Value"); let b=ui.add(egui::DragValue::new(&mut p[1]).speed(0.01)).changed();
                                if a||b {let mut next=spline.clone();next.points=move_points(&spline.points,i,[p[0]-old[0],p[1]-old[1]],false,false);if let Some(op)=changed_op(graph,key,next){changed=Some(op);}}
                            } else {ui.weak("Select key");}
                            ui.label(&spline.name);
                        }
                    }
                });
                let size=Vec2::new(ui.available_width().max(60.0),(height-30.0).max(60.0));
                let (rect,response)=ui.allocate_exact_size(size,Sense::click_and_drag());
                let plot=rect.shrink2(Vec2::new(30.0,18.0));
                if plot.width()<=1.0||plot.height()<=1.0{return;}
                let range=self.range.get_or_insert([timeline[0],timeline[1],-1.0,1.0]);
                let pointer=ui.ctx().pointer_hover_pos();
                let (scroll,delta,middle,modifiers)=ui.ctx().input(|i|(i.smooth_scroll_delta.y,i.pointer.delta(),i.pointer.middle_down(),i.modifiers));
                if response.hovered() {
                    if middle {
                        let dx=-(delta.x/plot.width()) as f64*(range[1]-range[0]);let dy=(delta.y/plot.height()) as f64*(range[3]-range[2]);
                        range[0]+=dx;range[1]+=dx;range[2]+=dy;range[3]+=dy;
                    }
                    if scroll!=0.0 {
                        let factor=(-f64::from(scroll)*0.002).exp().clamp(0.5,2.0);let p=pointer.unwrap_or(plot.center());
                        let u=f64::from(((p.x-plot.left())/plot.width()).clamp(0.0,1.0));let v=f64::from(((plot.bottom()-p.y)/plot.height()).clamp(0.0,1.0));
                        let x=range[0]+u*(range[1]-range[0]);let y=range[2]+v*(range[3]-range[2]);
                        if !modifiers.shift&&(range[1]-range[0])*factor>1e-9&&(range[1]-range[0])*factor<1e9{range[0]=x+(range[0]-x)*factor;range[1]=x+(range[1]-x)*factor;}
                        if (range[3]-range[2])*factor>1e-9&&(range[3]-range[2])*factor<1e9{range[2]=y+(range[2]-y)*factor;range[3]=y+(range[3]-y)*factor;}
                    }
                }
                let range=*range;
                let point=|x:f64,y:f64| Pos2::new(plot.left()+((x-range[0])/(range[1]-range[0])) as f32*plot.width(),plot.bottom()-((y-range[2])/(range[3]-range[2])) as f32*plot.height());
                let value=|p:Pos2| [range[0]+f64::from((p.x-plot.left())/plot.width())*(range[1]-range[0]),range[2]+f64::from((plot.bottom()-p.y)/plot.height())*(range[3]-range[2])];
                let painter=ui.painter_at(rect);painter.rect_filled(rect,egui::CornerRadius::ZERO,Color32::from_gray(25));
                let clipped=painter.with_clip_rect(plot.intersect(rect));
                for i in 0..=5 {
                    let t=f64::from(i)/5.0;let x=range[0]+t*(range[1]-range[0]);let y=range[2]+t*(range[3]-range[2]);
                    clipped.line_segment([point(x,range[2]),point(x,range[3])],Stroke::new(0.6,Color32::from_gray(60)));
                    clipped.line_segment([point(range[0],y),point(range[1],y)],Stroke::new(0.6,Color32::from_gray(60)));
                    painter.text(point(x,range[2])+Vec2::new(0.0,4.0),egui::Align2::CENTER_TOP,format!("{x:.2}"),egui::FontId::monospace(9.0),Color32::GRAY);
                    painter.text(point(range[0],y)-Vec2::new(3.0,0.0),egui::Align2::RIGHT_CENTER,format!("{y:.2}"),egui::FontId::monospace(9.0),Color32::GRAY);
                }
                let primary=ui.ctx().input(|i|i.pointer.primary_down());
                let pressed=ui.ctx().input(|i|i.pointer.press_origin());
                let key_hit=|spline:&AnimSpline,p:Pos2|spline.points.iter().enumerate().map(|(i,v)|(i,p.distance(point(v[0],v[1])))).filter(|(_,d)|*d<10.0).min_by(|a,b|a.1.total_cmp(&b.1)).map(|(i,_)|i);
                // The top handle always scrubs time; elsewhere a selected key has
                // priority over the line, so coincident keys remain draggable.
                let marker_x=point(time,range[2]).x;
                if response.drag_started()&&primary&&!middle {
                    if let Some(p)=pressed {
                        let near_marker=plot.expand(6.0).contains(p)&&(p.x-marker_x).abs()<=7.0;
                        let near_key=self.active.and_then(|key|spline_at(graph,key)).and_then(|spline|key_hit(spline,p)).is_some();
                        if near_marker&&(p.y<=plot.top()+12.0||!near_key){self.dragging_time=true;self.dragging=None;}
                    }
                }
                let scrubbing=self.dragging_time;
                if scrubbing&&(response.dragged()||response.drag_stopped()) {
                    if let Some(p)=response.interact_pointer_pos().or(pointer) {
                        time=scrub_time(value(p)[0],timeline,modifiers.ctrl);
                    }
                }
                let mut double_click=None;
                if !scrubbing&&response.double_clicked() {
                    if let Some(p)=pointer.filter(|p|plot.contains(*p)) {
                        // Measure distance to sampled line segments, not just a vertical
                        // distance at the pointer X. Steep curves can be picked too.
                        let mut nearest=None;
                        for (node,splines) in &curves {for (index,spline) in splines.iter().enumerate() {
                            let key=(node.id,index);if !self.visible.contains(&key){continue;}
                            let mut a=point(value(Pos2::new(p.x-10.0,p.y))[0],spline.evaluate(value(Pos2::new(p.x-10.0,p.y))[0]));
                            let mut d=f32::INFINITY;
                            for step in 1..=20 {
                                let x=value(Pos2::new(p.x-10.0+step as f32,p.y))[0];let b=point(x,spline.evaluate(x));
                                d=d.min(segment_distance(p,a,b));a=b;
                            }
                            if d<10.0&&nearest.is_none_or(|(old_key,old): (CurveKey,f32)|d<old-0.1||((d-old).abs()<=0.1&&Some(old_key)==self.active&&Some(key)!=self.active)){nearest=Some((key,d));}
                        }}
                        match nearest {
                            Some((key,_)) if self.active!=Some(key)=>self.activate(key),
                            Some((_,_))=>double_click=Some((p,true)),
                            None if self.active.is_some()=>double_click=Some((p,false)),
                            None=>{},
                        }
                    }
                }
                if !scrubbing {if let Some(key)=self.active {if let Some(spline)=spline_at(graph,key) {
                    let mut next=spline.clone();
                    if response.clicked()&&!response.double_clicked() {self.selected=pointer.and_then(|p|key_hit(spline,p));}
                    if let Some((p,on_curve))=double_click {
                        self.selected=key_hit(spline,p).or_else(||if on_curve {key_at_time(&mut next,value(p)[0])}else{insert_key_at(&mut next,value(p))});
                    }
                    if response.drag_started()&&primary&&!middle {
                        if let Some(p)=pressed {if let Some(index)=key_hit(spline,p){self.selected=Some(index);self.dragging=Some(Drag{key,index,origin:value(p),points:spline.points.clone(),before:modifiers.alt,after:modifiers.ctrl});}}
                    }
                    if response.dragged()&&primary&&!middle {if let (Some(d),Some(p))=(&self.dragging,pointer) {if d.key==key {
                        let v=value(p);next.points=move_points(&d.points,d.index,[v[0]-d.origin[0],v[1]-d.origin[1]],d.before,d.after);
                    }}}
                    if response.secondary_clicked()&&next.points.len()>1 {if let Some(i)=pointer.and_then(|p|key_hit(spline,p)){next.points.remove(i);self.selected=None;self.dragging=None;}}
                    if !ui.ctx().egui_wants_keyboard_input()&&ui.ctx().input(|i|i.key_pressed(egui::Key::K)&&!i.modifiers.ctrl&&!i.modifiers.alt&&!i.modifiers.command&&!i.modifiers.shift) {
                        self.selected=key_at_time(&mut next,time);
                    }
                    if changed.is_none(){changed=changed_op(graph,key,next);}
                }}}
                if !primary{self.dragging=None;self.dragging_time=false;}
                let marker=point(time,range[2]).x;
                if marker>=plot.left()&&marker<=plot.right(){
                    clipped.line_segment([Pos2::new(marker,plot.top()),Pos2::new(marker,plot.bottom())],Stroke::new(1.2,Color32::YELLOW));
                    clipped.add(egui::Shape::convex_polygon(vec![Pos2::new(marker-5.0,plot.top()),Pos2::new(marker+5.0,plot.top()),Pos2::new(marker,plot.top()+8.0)],Color32::YELLOW,Stroke::NONE));
                }
                let mut labels=Vec::new();
                for (node,splines) in &curves {for (index,spline) in splines.iter().enumerate() {
                    let key=(node.id,index);if !self.visible.contains(&key){continue;}
                    let active=self.active==Some(key);
                    let preview=changed.as_ref().and_then(|(id,op)|if *id==key.0 {if let NodeOp::AnimCurve{splines,..}=op{splines.get(index)}else{None}}else{None});
                    let spline=preview.unwrap_or(spline);
                    let c=Color32::from_rgb(spline.color[0],spline.color[1],spline.color[2]);
                    let Some(first)=spline.points.first() else{continue;};let Some(last)=spline.points.last() else{continue;};
                    let mut xs:Vec<f64>=(0..=256).map(|i|range[0]+f64::from(i)/256.0*(range[1]-range[0])).collect();
                    xs.extend(spline.points.iter().map(|p|p[0]).filter(|x|*x>=range[0]&&*x<=range[1]));xs.sort_by(f64::total_cmp);
                    // Dashed extensions are measured in screen pixels, independently of zoom.
                    let mut phase=0.0_f32;
                    for pair in xs.windows(2) {
                        let a=point(pair[0],spline.evaluate(pair[0]));let b=point(pair[1],spline.evaluate(pair[1]));
                        if pair[1]<=first[0]||pair[0]>=last[0] {
                            let length=a.distance(b);if length.is_finite()&&length>0.0 {
                                let mut pos=0.0_f32;let cap=length.min(4096.0);
                                while pos<cap {let span=(4.0-phase%4.0).min(cap-pos);if span<=0.0{break;}if (phase/4.0).floor() as i64%2==0{clipped.line_segment([a+(b-a)*(pos/length),a+(b-a)*((pos+span)/length)],Stroke::new(0.8,c));}phase=(phase+span)%8.0;pos+=span;}
                            }
                        } else {clipped.line_segment([a,b],Stroke::new(if active{2.0}else{1.25},c));phase=0.0;}
                    }
                    if active {for (i,p) in spline.points.iter().enumerate(){let pos=point(p[0],p[1]);clipped.circle_filled(pos,if self.selected==Some(i){5.0}else{3.5},c);if self.selected==Some(i){clipped.circle_stroke(pos,6.5,Stroke::new(1.4,Color32::WHITE));}}}
                    let y=spline.evaluate(time);let p=point(time,y);
                    if plot.contains(p){clipped.circle_filled(p,3.5,Color32::YELLOW);labels.push((p,y));}
                }}
                // Always show the value directly at the intersection, without
                // the delayed egui tooltip or the node/parameter/time prefix.
                labels.sort_by(|a,b|a.0.y.total_cmp(&b.0.y));
                let mut occupied:Vec<egui::Rect>=Vec::new();
                for (p,y) in labels {
                    let label=format!("{y:.4}");
                    let galley=clipped.layout_no_wrap(label,egui::FontId::proportional(13.0),Color32::WHITE);
                    let size=galley.size()+Vec2::new(8.0,4.0);
                    let mut chosen=None;
                    for offset in [0.0,1.0,-1.0,2.0,-2.0,3.0,-3.0] {
                        for right in [true,false] {
                            let x=if right{p.x+8.0}else{p.x-8.0-size.x};
                            if x<plot.left()||x+size.x>plot.right(){continue;}
                            let top=(p.y-size.y*0.5+offset*(size.y+2.0)).clamp(plot.top(),(plot.bottom()-size.y).max(plot.top()));
                            let r=egui::Rect::from_min_size(Pos2::new(x,top),size);
                            if !occupied.iter().any(|other|other.intersects(r)){chosen=Some(r);break;}
                        }
                        if chosen.is_some(){break;}
                    }
                    let r=chosen.unwrap_or_else(||egui::Rect::from_min_size(Pos2::new((p.x+8.0).clamp(plot.left(),(plot.right()-size.x).max(plot.left())),(p.y-size.y*0.5).clamp(plot.top(),(plot.bottom()-size.y).max(plot.top()))),size));
                    occupied.push(r);
                    clipped.rect_filled(r,egui::CornerRadius::same(2),Color32::from_black_alpha(215));
                    clipped.galley(r.min+Vec2::new(4.0,2.0),galley,Color32::WHITE);
                }
            });
        });
        *playhead=time;
        changed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn frame_checked_curves_ignores_unchecked_and_keeps_active_independent() {
        let checked_spline = AnimSpline { points: vec![[2.0, -5.0], [20.0, 3.0]], ..Default::default() };
        let another_checked = AnimSpline { points: vec![[50.0, 12.0], [60.0, 20.0]], ..Default::default() };
        let unchecked = AnimSpline { points: vec![[500.0, -100.0], [600.0, 100.0]], ..Default::default() };
        let mut checked = HashSet::new();
        checked.insert((1, 0));
        checked.insert((2, 0));
        let all = frame_checked_splines([((1, 0), &checked_spline), ((2, 0), &another_checked), ((3, 0), &unchecked)], &checked).expect("checked curves");
        assert!(all[0] < 2.0 && all[1] > 60.0 && all[1] < 500.0);
        assert!(all[2] < -5.0 && all[3] > 20.0 && all[3] < 100.0);
        let active = frame_splines(std::iter::once(&another_checked)).expect("active curve");
        assert!(active[0] > 20.0 && active[1] > 60.0 && active[2] > -5.0);
        assert_eq!(checked.len(), 2);
        assert!(frame_checked_splines([((3, 0), &unchecked)], &checked).is_none());
        assert!(frame_checked_splines([((1, 0), &checked_spline)], &HashSet::new()).is_none());
        let constant = AnimSpline { points: vec![[10.0, 2.0]], ..Default::default() };
        let range = frame_splines(std::iter::once(&constant)).expect("constant curve");
        assert!(range.iter().all(|value| value.is_finite()) && range[1] > range[0] && range[3] > range[2]);
    }
    #[test]
    fn group_move_and_neighbor_limit() {
        let p=[[1.0,1.0],[5.0,2.0],[9.0,3.0]];
        assert_eq!(move_points(&p,1,[2.0,3.0],false,true),vec![[1.0,1.0],[7.0,5.0],[11.0,6.0]]);
        assert_eq!(move_points(&p,1,[-2.0,3.0],true,false),vec![[-1.0,4.0],[3.0,5.0],[9.0,3.0]]);
        let q=move_points(&p,1,[100.0,0.0],false,false);assert!(q[1][0]<9.0);assert_eq!(q[2],p[2]);
    }
    #[test]
    fn scrub_keeps_fraction_unless_ctrl_is_held() {
        assert_eq!(scrub_time(9.25,[1.0,100.0],false),9.25);
        assert_eq!(scrub_time(9.6,[1.0,100.0],true),10.0);
        assert_eq!(scrub_time(-5.0,[1.0,100.0],false),1.0);
    }
    #[test]
    fn curve_pick_detects_steep_segment_and_insert_at_pointer() {
        assert!(segment_distance(Pos2::new(2.0,5.0),Pos2::new(0.0,0.0),Pos2::new(0.0,10.0))<3.0);
        let mut s=AnimSpline{points:vec![[1.0,1.0],[9.0,9.0]],..Default::default()};
        assert_eq!(insert_key_at(&mut s,[5.0,2.0]),Some(1));
        assert_eq!(s.points[1],[5.0,2.0]);
        assert_eq!(insert_key_at(&mut s,[5.0,3.0]),Some(1));
        assert_eq!(s.points[1],[5.0,2.0]);
    }
    #[test]
    fn insert_key_uses_curve_value_and_no_duplicates() {
        let mut s=AnimSpline{points:vec![[1.0,1.0],[9.0,9.0]],..Default::default()};
        let y=s.evaluate(5.0);assert_eq!(key_at_time(&mut s,5.0),Some(1));assert_eq!(s.points[1],[5.0,y]);assert_eq!(key_at_time(&mut s,5.0),Some(1));assert_eq!(s.points.len(),3);
    }
}
