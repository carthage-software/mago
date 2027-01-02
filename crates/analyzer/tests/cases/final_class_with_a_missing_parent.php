<?php

declare(strict_types=1);

// @mago-expect analysis:non-existent-class-like
final class KnownNode extends \Vendor\AbstractNode
{
    public function number(): int
    {
        return 1;
    }
}

final class UnrelatedNode
{
    public function number(): int
    {
        return 2;
    }
}

// @mago-expect analysis:non-existent-class-like
function number_of(\Vendor\Node $node): int
{
    // @mago-expect analysis:non-existent-class-like
    if (!$node instanceof \Vendor\FunctionNode && !$node instanceof KnownNode) {
        return 0;
    }

    // @mago-expect analysis:non-existent-class-like
    if ($node instanceof \Vendor\FunctionNode) {
        return 1;
    }

    return $node->number();
}

// @mago-expect analysis:non-existent-class-like
function never_this_one(\Vendor\Node $node): void
{
    if ($node instanceof UnrelatedNode) {
        \Mago\confirm($node, 'never');
    }
}
