<?php

declare(strict_types=1);

/**
 * @phpstan-type Node array{value: int, children: list<Node>}
 */
final class RecursiveTree
{
    /**
     * @param Node $node
     */
    public function deep(array $node): int
    {
        $total = $node['children'][0]['children'][0]['value'];
        foreach ($node['children'] as $child) {
            $total += $child['value'];
        }

        return $total;
    }
}

/**
 * @phpstan-type Selection array<string, true|Selection>
 */
final class RecursiveSelection
{
    /**
     * @param Selection $selection
     */
    public function nested(array $selection): bool
    {
        // @mago-expect analysis:possibly-undefined-string-array-index
        if (is_array($selection['a'])) {
            // @mago-expect analysis:possibly-undefined-string-array-index
            return $selection['a']['b'] === true;
        }

        return false;
    }
}
