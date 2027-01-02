<?php

declare(strict_types=1);

// @mago-expect analysis:non-existent-class-like
function wants_node(\Vendor\Node $node): void
{
    echo get_debug_type($node);
}

/**
 * @mago-expect analysis:non-existent-class-like
 *
 * @param list<\Vendor\Node> $nodes
 */
function wants_nodes(array $nodes): void
{
    echo count($nodes);
}

/**
 * @mago-expect analysis:non-existent-class-like
 *
 * @param \Vendor\Box<int> $box
 */
function wants_box(\Vendor\Box $box): void
{
    echo get_debug_type($box);
}

// @mago-expect analysis:non-existent-class-like
class KnownChild extends \Vendor\Node {}

final class Unrelated {}

function after_instanceof(mixed $value): void
{
    // @mago-expect analysis:non-existent-class-like
    if ($value instanceof \Vendor\Node) {
        wants_node($value);
        wants_nodes([$value]);
    }

    // @mago-expect analysis:non-existent-class-like
    if ($value instanceof \VENDOR\node) {
        wants_node($value);
    }
}

// @mago-expect analysis:non-existent-class-like
function returned(mixed $value): ?\Vendor\Node
{
    // @mago-expect analysis:non-existent-class-like
    return $value instanceof \Vendor\Node ? $value : null;
}

// @mago-expect analysis:non-existent-class-like
function without_type_arguments(\Vendor\Box $box): void
{
    wants_box($box);
}

function child_of_a_missing_class(KnownChild $child): void
{
    wants_node($child);
}

/**
 * @mago-expect analysis:non-existent-class-like
 *
 * @return \Vendor\Node
 */
function documented_object(KnownChild $child): object
{
    return $child;
}

function unrelated_class(Unrelated $unrelated): void
{
    // @mago-expect analysis:possibly-invalid-argument
    wants_node($unrelated);
}

function text(string $text): void
{
    // @mago-expect analysis:invalid-argument
    wants_node($text);
}
