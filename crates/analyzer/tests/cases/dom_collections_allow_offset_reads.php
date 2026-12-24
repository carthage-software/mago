<?php

declare(strict_types=1);

function dom_collection_offsets(DOMNamedNodeMap $map, Dom\NodeList $nodes, Dom\NamedNodeMap $attributes, Dom\HTMLCollection $collection): string
{
    return ($map[0]?->nodeName ?? '')
        . ($map['id']?->nodeValue ?? '')
        . ($nodes[0]?->nodeName ?? '')
        . ($attributes['id']?->value ?? '')
        . ($collection[0]?->tagName ?? '');
}
