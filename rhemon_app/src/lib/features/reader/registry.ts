// SPDX-License-Identifier: AGPL-3.0-only

import type { Component } from 'svelte';
import type { KnownNode, KnownNodeType } from '#lib/features/documents/types.ts';
import type { NodeProps } from './context.ts';
import NodeChildren from './NodeChildren.svelte';
import Chart from './nodes/Chart.svelte';
import Connector from './nodes/Connector.svelte';
import Facts from './nodes/Facts.svelte';
import Figure from './nodes/Figure.svelte';
import Formula from './nodes/Formula.svelte';
import Group from './nodes/Group.svelte';
import Heading from './nodes/Heading.svelte';
import Path from './nodes/Path.svelte';
import Redacted from './nodes/Redacted.svelte';
import Section from './nodes/Section.svelte';
import Shape from './nodes/Shape.svelte';
import Table from './nodes/Table.svelte';
import Text from './nodes/Text.svelte';

type NodeComponents = {
	[Type in KnownNodeType]: Component<NodeProps<Extract<KnownNode, { type: Type }>>>;
};

const NODE_COMPONENTS: NodeComponents = {
	article: NodeChildren,
	profile: NodeChildren,
	section: Section,
	group: Group,
	heading: Heading,
	text: Text,
	figure: Figure,
	facts: Facts,
	shape: Shape,
	path: Path,
	table: Table,
	chart: Chart,
	formula: Formula,
	connector: Connector,
	redacted: Redacted
};

export function resolveNodeComponent(node: KnownNode): Component<NodeProps<KnownNode>> {
	return NODE_COMPONENTS[node.type] as Component<NodeProps<KnownNode>>;
}
