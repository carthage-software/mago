<?php

declare(strict_types=1);

// @mago-expect analysis:non-existent-class-like
function length_after_a_copy(\Vendor\Node $node): int
{
    // @mago-expect analysis:non-existent-class-like
    if ($node instanceof \Vendor\Pair) {
        $copy = clone $node;
        $copy->left = 1;
    } else {
        $copy = clone $node;
    }

    unset($copy);

    // @mago-expect analysis:invalid-argument
    return strlen(5);
}
