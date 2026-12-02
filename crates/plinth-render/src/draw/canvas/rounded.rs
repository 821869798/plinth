//! 圆角形状、裁切和阴影。

use super::*;

impl Canvas<'_> {
    /// 绘制圆角矩形，四个角的半径依次是左上、右上、右下、左下。
    ///
    /// 半径超过短边的一半时按一半计。圆角边缘按像素中心到圆弧的距离做抗锯齿。
    /// 跳过 `covered` 中的像素。
    pub fn rounded_rect(
        &mut self,
        area: IRect,
        radii: [f32; 4],
        color: u32,
        clip: IRect,
        covered: Option<Covered>,
        tint: Option<Tinted<'_>>,
    ) {
        let limit = ((area.x1 - area.x0).min(area.y1 - area.y0) as f32 / 2.0).max(0.0);
        let radii = radii.map(|r| r.clamp(0.0, limit));

        if radii.iter().all(|&r| r <= 0.5) {
            self.rect(area, color, clip, covered, tint);
            return;
        }

        let Some(v) = self.visible(area, clip) else {
            return;
        };
        let center = (
            (area.x0 + area.x1) as f32 / 2.0,
            (area.y0 + area.y1) as f32 / 2.0,
        );
        let opaque = color >> 24 == 0xff;
        // 距上下边都不小于最大半径的行整行为实心，其余行中距左右边都不小于最大半径的像素也为
        // 实心；只有四个角需要计算到圆弧的距离。
        let r_max = radii.iter().copied().fold(0.0, f32::max).ceil() as i32;

        for y in v.y0..v.y1 {
            let py = y as f32 + 0.5;
            let (solid0, solid1) = if y >= area.y0 + r_max && y < area.y1 - r_max {
                (i32::MIN, i32::MAX)
            } else {
                (area.x0 + r_max, area.x1 - r_max)
            };

            for (a, b) in uncovered(v, covered, y) {
                // 每段分为三部分：左角、实心部分、右角。矩形宽度小于两个半径之和时实心部分为空。
                let mid0 = solid0.clamp(a, b);
                let mid1 = solid1.clamp(mid0, b);
                let row = self.span(y, a, b);
                let (left, rest) = row.split_at_mut((mid0 - a) as usize);
                let (mid, right) = rest.split_at_mut((mid1 - mid0) as usize);

                if let Some(tint) = tint {
                    tint.write(y, mid0, mid);
                } else if opaque {
                    mid.fill(color);
                } else {
                    wide::mix_span(mid, color, color >> 24);
                }

                for (start, part) in [(a, left), (mid1, right)] {
                    for (i, p) in part.iter_mut().enumerate() {
                        let px = (start + i as i32) as f32 + 0.5;
                        let r = corner_radius(radii, px < center.0, py < center.1);
                        let d = rounded_distance(area, r, px, py);
                        let cov = ((0.5 - d).clamp(0.0, 1.0) * 255.0) as u32;

                        if cov > 0 {
                            let color = tint.map_or(color, |t| t.at(start + i as i32, y));
                            *p = blend(*p, color, cov);
                        }
                    }
                }
            }
        }
    }

    /// 把圆角矩形 `area` 四个角圆弧外侧的像素填充为 `color`，圆弧上的像素按覆盖比例混合。
    ///
    /// 半径超过短边的一半时按一半计。区域内的内容先按直角矩形绘制，再由本方法修整为圆角，
    /// 内容无需各自按圆角裁剪。
    pub fn round_corners(
        &mut self,
        area: IRect,
        radius: f32,
        color: u32,
        clip: IRect,
        tint: Option<Tinted<'_>>,
    ) {
        let limit = ((area.x1 - area.x0).min(area.y1 - area.y0) as f32 / 2.0).max(0.0);
        let r = radius.clamp(0.0, limit);
        if r <= 0.5 {
            return;
        }

        let n = r.ceil() as i32;
        let corners = [
            IRect::new(area.x0, area.y0, n, n),
            IRect::new(area.x1 - n, area.y0, n, n),
            IRect::new(area.x1 - n, area.y1 - n, n, n),
            IRect::new(area.x0, area.y1 - n, n, n),
        ];

        for corner in corners {
            let Some(v) = self.visible(corner, clip) else {
                continue;
            };

            for y in v.y0..v.y1 {
                let py = y as f32 + 0.5;

                for (i, p) in self.span(y, v.x0, v.x1).iter_mut().enumerate() {
                    let px = (v.x0 + i as i32) as f32 + 0.5;
                    let d = rounded_distance(area, r, px, py);
                    let cov = ((0.5 + d).clamp(0.0, 1.0) * 255.0) as u32;

                    if cov > 0 {
                        let color = tint.map_or(color, |t| t.at(v.x0 + i as i32, y));
                        *p = blend(*p, color, cov);
                    }
                }
            }
        }
    }

    /// 绘制圆角矩形的柔和阴影：边缘内外各 `blur` 像素按平滑曲线过渡，近似高斯模糊。
    ///
    /// 跳过 `covered` 中的像素。
    pub fn shadow(
        &mut self,
        area: IRect,
        radius: f32,
        blur: f32,
        color: u32,
        clip: IRect,
        covered: Option<Covered>,
    ) {
        let spread = blur.ceil() as i32;
        let outer = IRect {
            x0: area.x0 - spread,
            y0: area.y0 - spread,
            x1: area.x1 + spread,
            y1: area.y1 + spread,
        };
        let Some(v) = self.visible(outer, clip) else {
            return;
        };
        let r = radius
            .min((area.x1 - area.x0).min(area.y1 - area.y0) as f32 / 2.0)
            .max(0.0);
        let alpha = ((color >> 24) & 0xff) as f32;

        let half_w = (area.x1 - area.x0) as f32 / 2.0;
        let half_h = (area.y1 - area.y0) as f32 / 2.0;
        let (cx, cy) = (area.x0 as f32 + half_w, area.y0 as f32 + half_h);
        let opacity = |distance: f32| {
            let u = ((distance / blur + 1.0) / 2.0).clamp(0.0, 1.0);
            (alpha * (1.0 - u * u * (3.0 - 2.0 * u))) as u32
        };
        for y in v.y0..v.y1 {
            let py = y as f32 + 0.5;
            // The nearest edge across the middle of a row is horizontal, so these pixels
            // share one opacity. Only the shorter side spans need per-pixel distance.
            let qy = (py - cy).abs() - (half_h - r);
            let middle = (half_w - r) + qy.min(0.0);
            let left = (cx - middle - 0.5).ceil() as i32;
            let right = (cx + middle + 0.5).floor() as i32;
            let middle_alpha = opacity(qy - r);
            for (start, end) in uncovered(v, covered, y) {
                let left = left.clamp(start, end);
                let right = right.clamp(left, end);
                if middle_alpha != 0 {
                    wide::mix_span(self.span(y, left, right), color, middle_alpha);
                }
                for (start, end) in [(start, left), (right, end)] {
                    for (i, pixel) in self.span(y, start, end).iter_mut().enumerate() {
                        let px = (start + i as i32) as f32 + 0.5;
                        let qx = (px - cx).abs() - (half_w - r);
                        let distance = if qy <= 0.0 {
                            qx.max(qy)
                        } else {
                            let qx = qx.max(0.0);
                            (qx * qx + qy * qy).sqrt()
                        } - r;
                        *pixel = mix(*pixel, color, opacity(distance));
                    }
                }
            }
        }
    }
}
