// SPDX-License-Identifier: AGPL-3.0-only

export type NodeId = string;
export type SourceId = string;
export type AssetId = string;

export interface UnknownFields {
	[field: string]: unknown;
}

export type Breakpoint = 'compact' | 'medium' | 'wide';

export interface Frame extends UnknownFields {
	x: number;
	y: number;
	width: number;
	height: number;
	rotation?: number;
	z: number;
}

export type Frames = Partial<Record<Breakpoint, Frame>> & UnknownFields;

export interface ColumnGrid extends UnknownFields {
	count: number;
	gutter?: number;
	margin?: number;
}

export interface FreeLayout extends UnknownFields {
	mode: 'free';
	width: number;
	height: number;
	paddingBottom?: number;
	columnGrid?: ColumnGrid;
}

export type AutoDirection = 'row' | 'column';

export type AutoAlign = 'start' | 'center' | 'end' | 'stretch';

export interface AutoLayout extends UnknownFields {
	mode: 'auto';
	direction: AutoDirection;
	gap: number;
	padding: number;
	align: AutoAlign;
}

export type KnownLayout = FreeLayout | AutoLayout;

export interface UnknownLayout extends UnknownFields {
	mode: string;
}

export type Layout = KnownLayout | UnknownLayout;

export type Layouts = Partial<Record<Breakpoint, Layout>> & UnknownFields;

export type SimpleMarkType = 'emphasis' | 'strong' | 'code' | 'subscript' | 'superscript';

export interface SimpleMark extends UnknownFields {
	type: SimpleMarkType;
}

export interface LinkMark extends UnknownFields {
	type: 'link';
	href: string;
}

export type KnownMark = SimpleMark | LinkMark;

export interface UnknownMark extends UnknownFields {
	type: string;
}

export type Mark = KnownMark | UnknownMark;

export interface TextInline extends UnknownFields {
	type: 'text';
	text: string;
	marks?: Mark[];
}

export interface CitationInline extends UnknownFields {
	type: 'citation';
	id: string;
	sources: SourceId[];
	locator?: string;
}

export interface RedactionInline extends UnknownFields {
	type: 'redaction';
}

export interface MathInline extends UnknownFields {
	type: 'math';
	tex: string;
	alt?: string;
}

export type KnownInline = TextInline | CitationInline | RedactionInline | MathInline;

export interface UnknownInline extends UnknownFields {
	type: string;
}

export type Inline = KnownInline | UnknownInline;

export interface ParagraphBlock extends UnknownFields {
	id: string;
	type: 'paragraph';
	content: Inline[];
}

export interface ListItem extends UnknownFields {
	id: string;
	content: Inline[];
}

export interface ListBlock extends UnknownFields {
	id: string;
	type: 'list';
	ordered: boolean;
	items: ListItem[];
}

export interface QuoteBlock extends UnknownFields {
	id: string;
	type: 'quote';
	content: Inline[];
	attribution?: Inline[];
}

export type KnownTextBlock = ParagraphBlock | QuoteBlock | ListBlock;

export interface UnknownTextBlock extends UnknownFields {
	id?: string;
	type: string;
}

export type TextBlock = KnownTextBlock | UnknownTextBlock;

export interface FactEntry extends UnknownFields {
	id: string;
	label: Inline[];
	value: Inline[];
}

export type ShapeKind =
	| 'rectangle'
	| 'ellipse'
	| 'triangle'
	| 'right-triangle'
	| 'diamond'
	| 'parallelogram'
	| 'trapezoid'
	| 'pentagon'
	| 'hexagon'
	| 'octagon'
	| 'star'
	| 'arrow'
	| 'double-arrow'
	| 'chevron'
	| 'cross'
	| 'speech-bubble';

export type FontFamily = 'sans' | 'reading' | 'serif' | 'mono';

export type TextAlign = 'start' | 'center' | 'end' | 'justify';

export type LineStyle = 'dashed' | 'dotted';

export interface Typography extends UnknownFields {
	font?: FontFamily;
	size?: number;
	weight?: number;
	lineHeight?: number;
	letterSpacing?: number;
	align?: TextAlign;
	paragraphSpacing?: number;
	color?: string;
}

export interface GradientStop extends UnknownFields {
	color: string;
	position: number;
}

export interface LinearGradient extends UnknownFields {
	type: 'linear';
	angle: number;
	stops: GradientStop[];
}

export interface RadialGradient extends UnknownFields {
	type: 'radial';
	x: number;
	y: number;
	radius: number;
	stops: GradientStop[];
}

export type Gradient = LinearGradient | RadialGradient;

export type BackgroundFit = 'cover' | 'contain' | 'tile';

export interface BackgroundImage extends UnknownFields {
	media: AssetId;
	fit: BackgroundFit;
	x?: number;
	y?: number;
	scale?: number;
	opacity?: number;
}

export interface Background extends UnknownFields {
	color?: string;
	gradient?: Gradient;
	image?: BackgroundImage;
}

export interface Border extends UnknownFields {
	color: string;
	width: number;
	line?: LineStyle;
}

export interface Shadow extends UnknownFields {
	x: number;
	y: number;
	blur: number;
	spread?: number;
	color: string;
}

export interface NodeStyle extends UnknownFields {
	typography?: Typography;
	background?: Background;
	border?: Border;
	radius?: number;
	padding?: number;
	shadows?: Shadow[];
}

export interface Swatch extends UnknownFields {
	id: string;
	color: string;
	name?: string;
}

export interface StylePreset extends UnknownFields {
	id: string;
	name: string;
	style: NodeStyle;
}

export interface LayerFields {
	name?: string;
	locked?: boolean;
}

export interface ArticleNode extends UnknownFields {
	type: 'article';
	children: NodeId[];
	layouts?: Layouts;
	palette?: Swatch[];
	stylePresets?: StylePreset[];
	style?: NodeStyle;
	stylePreset?: string;
}

export interface ProfileNode extends UnknownFields {
	type: 'profile';
	children: NodeId[];
	layouts?: Layouts;
	palette?: Swatch[];
	stylePresets?: StylePreset[];
	style?: NodeStyle;
	stylePreset?: string;
}

export interface SectionNode extends UnknownFields, LayerFields {
	type: 'section';
	children: NodeId[];
}

export interface GroupNode extends UnknownFields, LayerFields {
	type: 'group';
	children: NodeId[];
	layouts?: Layouts;
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export interface HeadingNode extends UnknownFields, LayerFields {
	type: 'heading';
	content: Inline[];
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export interface TextNode extends UnknownFields, LayerFields {
	type: 'text';
	blocks: TextBlock[];
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export interface ImageCrop extends UnknownFields {
	x: number;
	y: number;
	width: number;
	height: number;
}

export type ImageFit = 'cover' | 'contain';

export interface FigureNode extends UnknownFields, LayerFields {
	type: 'figure';
	media: AssetId;
	alt: string;
	decorative?: boolean;
	caption?: Inline[];
	crop?: ImageCrop;
	fit?: ImageFit;
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export interface FactsNode extends UnknownFields, LayerFields {
	type: 'facts';
	entries: FactEntry[];
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export interface ShapeNode extends UnknownFields, LayerFields {
	type: 'shape';
	shape: ShapeKind;
	fill: string;
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export interface PathHandle extends UnknownFields {
	x: number;
	y: number;
}

export interface PathPoint extends UnknownFields {
	x: number;
	y: number;
	in?: PathHandle;
	out?: PathHandle;
}

export interface Stroke extends UnknownFields {
	color: string;
	width: number;
}

export interface PathNode extends UnknownFields, LayerFields {
	type: 'path';
	width: number;
	height: number;
	points: PathPoint[];
	closed?: boolean;
	fill?: string;
	stroke?: Stroke;
	alt?: string;
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export type CellAlign = 'start' | 'center' | 'end';

export type CellVerticalAlign = 'top' | 'middle' | 'bottom';

export interface TableCell extends UnknownFields {
	id: string;
	content: Inline[];
	colspan?: number;
	rowspan?: number;
	align?: CellAlign;
	valign?: CellVerticalAlign;
	fill?: string;
}

export interface TableRow extends UnknownFields {
	cells: TableCell[];
}

export interface TableColumn extends UnknownFields {
	width?: number;
}

export type TableLineDisplay = 'all' | 'rows' | 'outline' | 'none';

export interface TableLines extends UnknownFields {
	show: TableLineDisplay;
	color?: string;
	width?: number;
}

export interface TableNode extends UnknownFields, LayerFields {
	type: 'table';
	caption?: Inline[];
	columns: TableColumn[];
	rows: TableRow[];
	headerRows?: number;
	headerColumns?: number;
	lines?: TableLines;
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export type ChartKind = 'bar' | 'line' | 'area' | 'pie';

export type ChartLegend = 'top' | 'bottom' | 'none';

export interface ChartSeries extends UnknownFields {
	name: string;
	color?: string;
	values: (number | null)[];
}

export interface ChartCategoryAxis extends UnknownFields {
	title?: string;
}

export interface ChartValueAxis extends UnknownFields {
	title?: string;
	min?: number;
	max?: number;
}

export interface ChartNode extends UnknownFields, LayerFields {
	type: 'chart';
	chart: ChartKind;
	title: string;
	description?: string;
	categories: string[];
	series: ChartSeries[];
	unit?: string;
	xAxis?: ChartCategoryAxis;
	yAxis?: ChartValueAxis;
	horizontal?: boolean;
	stacked?: boolean;
	values?: boolean;
	legend?: ChartLegend;
	caption?: Inline[];
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export interface FormulaNode extends UnknownFields, LayerFields {
	type: 'formula';
	tex: string;
	alt?: string;
	caption?: Inline[];
	style?: NodeStyle;
	stylePreset?: string;
	frames?: Frames;
}

export type ConnectorSide = 'top' | 'right' | 'bottom' | 'left';

export interface ConnectorEnd extends UnknownFields {
	node: NodeId;
	side?: ConnectorSide;
}

export type ConnectorRoute = 'elbow' | 'curve';

export type ConnectorMarker = 'arrow' | 'triangle' | 'circle' | 'diamond' | 'bar';

export interface ConnectorStroke extends UnknownFields {
	color: string;
	width: number;
	line?: LineStyle;
}

export interface ConnectorNode extends UnknownFields, LayerFields {
	type: 'connector';
	from: ConnectorEnd;
	to: ConnectorEnd;
	route?: ConnectorRoute;
	stroke: ConnectorStroke;
	start?: ConnectorMarker;
	end?: ConnectorMarker;
	z?: number;
	alt?: string;
}

export interface RedactedNode extends UnknownFields {
	type: 'redacted';
	frames?: Frames;
}

export type KnownNode =
	| ArticleNode
	| ProfileNode
	| SectionNode
	| GroupNode
	| HeadingNode
	| TextNode
	| FigureNode
	| FactsNode
	| ShapeNode
	| PathNode
	| TableNode
	| ChartNode
	| FormulaNode
	| ConnectorNode
	| RedactedNode;

export type KnownNodeType = KnownNode['type'];

export type PlaceableNode = Exclude<
	KnownNode,
	ArticleNode | ProfileNode | SectionNode | ConnectorNode
>;

export interface UnknownNode extends UnknownFields {
	type: string;
	children?: NodeId[];
	frames?: Frames;
}

export type DocumentNode = KnownNode | UnknownNode;

export interface CslName extends UnknownFields {
	family?: string;
	given?: string;
	literal?: string;
}

export interface CslDate extends UnknownFields {
	'date-parts'?: (number | string)[][];
	literal?: string;
	raw?: string;
}

export interface CslItem extends UnknownFields {
	type?: string;
	title?: string;
	author?: CslName[];
	editor?: CslName[];
	issued?: CslDate;
	accessed?: CslDate;
	'container-title'?: string;
	volume?: string | number;
	issue?: string | number;
	page?: string | number;
	publisher?: string;
	'publisher-place'?: string;
	DOI?: string;
	URL?: string;
}

export interface CitableSource extends UnknownFields {
	csl: CslItem;
}

export interface RedactedSource extends UnknownFields {
	redacted: true;
}

export type Source = CitableSource | RedactedSource;

export interface ArticleDocument extends UnknownFields {
	schema: number;
	root: NodeId;
	nodes: Record<NodeId, DocumentNode>;
	sources: Record<SourceId, Source>;
}
