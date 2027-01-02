<?php

declare(strict_types=1);

final class Known
{
    public string $name = 'known';
}

/** @mago-expect analysis:non-existent-class-like */
function compared_with_null(\Vendor\Node $node): string
{
    /** @mago-expect analysis:invalid-property-access */
    return $node->name === null ? 'missing' : 'there';
}

/** @mago-expect analysis:non-existent-class-like */
function in_a_condition(\Vendor\Node $node): string
{
    /** @mago-expect analysis:invalid-property-access */
    if ($node->name) {
        return 'there';
    }

    return 'missing';
}

/** @mago-expect analysis:non-existent-class-like */
function nullsafe(?\Vendor\Node $node): string
{
    /** @mago-expect analysis:invalid-property-access */
    return $node?->name === null ? 'missing' : 'there';
}

/** @mago-expect analysis:non-existent-class-like */
function in_a_union(Known|\Vendor\Node $node): string
{
    /** @mago-expect analysis:invalid-property-access */
    return is_int($node->name) ? 'int' : 'other';
}

/** @mago-expect analysis:non-existent-class-like */
function set(\Vendor\Node $node): string
{
    return isset($node->name) ? 'there' : 'missing';
}

/** @mago-expect analysis:non-existent-class-like */
function defaulted(\Vendor\Node $node): mixed
{
    return $node->name ?? 'missing';
}

/** @mago-expect analysis:non-existent-class-like */
function written(\Vendor\Node $node): string
{
    /** @mago-expect analysis:invalid-property-access */
    $node->name = 'written';

    return $node->name;
}

function static_property(): string
{
    /** @mago-expect analysis:non-existent-class-like */
    return \Vendor\Node::$name === null ? 'missing' : 'there';
}

function static_property_set(): string
{
    return isset(\Vendor\Node::$name) ? 'there' : 'missing';
}

function static_property_written(): string
{
    /** @mago-expect analysis:non-existent-class-like */
    \Vendor\Node::$name = 'written';

    return \Vendor\Node::$name;
}

function property_of_a_scalar(int $number): string
{
    /** @mago-expect analysis:invalid-property-access,redundant-comparison,redundant-condition */
    return $number->name === null ? 'always' : 'never';
}
