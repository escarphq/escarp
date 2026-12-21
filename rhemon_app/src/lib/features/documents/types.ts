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

export interface FreeLayout extends UnknownFields {
	mode: 'free';
	width: number;
	height: number;
	paddingBottom?: number;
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

export type KnownInline = TextInline | CitationInline | RedactionInline;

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

export type KnownTextBlock = ParagraphBlock | ListBlock;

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

export type ShapeKind = 'rectangle' | 'ellipse';

export interface ArticleNode extends UnknownFields {
	type: 'article';
	children: NodeId[];
	layouts?: Layouts;
}

export interface ProfileNode extends UnknownFields {
	type: 'profile';
	children: NodeId[];
	layouts?: Layouts;
}

export interface SectionNode extends UnknownFields {
	type: 'section';
	children: NodeId[];
}

export interface GroupNode extends UnknownFields {
	type: 'group';
	children: NodeId[];
	layouts?: Layouts;
	frames?: Frames;
}

export interface HeadingNode extends UnknownFields {
	type: 'heading';
	content: Inline[];
	frames?: Frames;
}

export interface TextNode extends UnknownFields {
	type: 'text';
	blocks: TextBlock[];
	frames?: Frames;
}

export interface FigureNode extends UnknownFields {
	type: 'figure';
	media: AssetId;
	alt: string;
	decorative?: boolean;
	caption?: Inline[];
	frames?: Frames;
}

export interface FactsNode extends UnknownFields {
	type: 'facts';
	entries: FactEntry[];
	frames?: Frames;
}

export interface ShapeNode extends UnknownFields {
	type: 'shape';
	shape: ShapeKind;
	fill: string;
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

export interface PathNode extends UnknownFields {
	type: 'path';
	width: number;
	height: number;
	points: PathPoint[];
	closed?: boolean;
	fill?: string;
	stroke?: Stroke;
	alt?: string;
	frames?: Frames;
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
	| RedactedNode;

export type KnownNodeType = KnownNode['type'];

export type PlaceableNode = Exclude<KnownNode, ArticleNode | ProfileNode | SectionNode>;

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
