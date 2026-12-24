<?php

declare(strict_types=1);

/**
 * @type ImportedTreeGroup array{children: list<ImportedTreeGroup|ImportedTreeNode>, type: 'group'}
 * @type ImportedTreeNode array{children: list<ImportedTreeGroup|ImportedTreeNode>, condition: mixed}
 */
final class ImportedTreeAliases
{
    /**
     * @param ImportedTreeGroup $_group
     * @param ImportedTreeNode $_node
     */
    public function take(array $_group, array $_node): void
    {
    }
}

/**
 * @import-type ImportedTreeGroup from ImportedTreeAliases
 * @import-type ImportedTreeNode from ImportedTreeAliases
 */
final class ImportedTreeUser
{
    /**
     * @param ImportedTreeGroup $group
     * @param ImportedTreeNode $node
     * @param ImportedTreeAliases::ImportedTreeGroup $member
     */
    public function give(array $group, array $node, array $member): void
    {
        (new ImportedTreeAliases())->take($group, $node);
        (new ImportedTreeAliases())->take($member, $node);
    }
}
