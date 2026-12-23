<?php

declare(strict_types=1);

/**
 * @type Tree = array{value: int, children: list<Tree>}
 */
final class LoopNestingRecursiveAliasForest
{
    /**
     * @param Tree $tree
     * @param list<int> $values
     *
     * @return Tree
     */
    public static function wrap(array $tree, array $values): array
    {
        foreach ($values as $value) {
            $tree = ['value' => $value, 'children' => [$tree]];
        }

        return $tree;
    }
}
