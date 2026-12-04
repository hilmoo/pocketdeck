import button from "./button.js";
import clock from "./clock.js";
import date from "./date.js";
import metrolist from "./metrolist.js";

export const widgets = [button, clock, date, metrolist];
export const widgetsByType = new Map(widgets.map((widget) => [widget.type, widget]));
