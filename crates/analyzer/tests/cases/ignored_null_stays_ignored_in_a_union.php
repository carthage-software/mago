<?php

declare(strict_types=1);

final class IgnoredNullNode
{
    /** @ignore-nullable-return */
    public function child(): ?IgnoredNullNode
    {
        return mt_rand(0, 1) === 1 ? new IgnoredNullNode() : null;
    }

    public function parent(): ?IgnoredNullNode
    {
        return mt_rand(0, 1) === 1 ? new IgnoredNullNode() : null;
    }
}

function takes_a_node(IgnoredNullNode $_node): void {}

function either_child(IgnoredNullNode $node, bool $flag): void
{
    takes_a_node($node->child() ?? $node->child());
    takes_a_node($flag ? $node->child() : $node);
    takes_a_node($flag ? $node : $node->child());

    $last = $node;
    while (mt_rand(0, 5) > 1) {
        $last = $node->child();
    }

    takes_a_node($last);
}

function a_real_null_counts(IgnoredNullNode $node, bool $flag): void
{
    // @mago-expect analysis:possibly-null-argument
    takes_a_node($node->child() ?? $node->parent());
    // @mago-expect analysis:possibly-null-argument
    takes_a_node($flag ? $node->child() : $node->parent());
    // @mago-expect analysis:possibly-null-argument
    takes_a_node($flag ? $node->child() : null);
}
