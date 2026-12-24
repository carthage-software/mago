<?php

declare(strict_types=1);

/**
 * @type RecursiveGroupA array{children: list<RecursiveGroupA|RecursiveNodeA>, label: string, type: 'group'}
 * @type RecursiveNodeA array{children: list<RecursiveGroupA|RecursiveNodeA>, label: string, type: 'node'}
 */
final class RecursiveAliasesA
{
}

/**
 * @type RecursiveGroupB array{children: list<RecursiveGroupB|RecursiveNodeB>, label: string, type: 'group'}
 * @type RecursiveNodeB array{children: list<RecursiveGroupB|RecursiveNodeB>, label: string, type: 'node'}
 */
final class RecursiveAliasesB
{
}

/**
 * @type RecursiveGroupC array{children: list<RecursiveGroupC|RecursiveNodeC>, label: int, type: 'group'}
 * @type RecursiveNodeC array{children: list<RecursiveGroupC|RecursiveNodeC>, label: int, type: 'node'}
 */
final class RecursiveAliasesC
{
}

/**
 * @param RecursiveAliasesA::RecursiveNodeA $_node
 */
function recursive_aliases_take_a(array $_node): void
{
}

/**
 * @param RecursiveAliasesB::RecursiveNodeB $b
 * @param RecursiveAliasesC::RecursiveNodeC $c
 */
function equivalent_recursive_aliases_are_compatible(array $b, array $c): void
{
    recursive_aliases_take_a($b);

    // @mago-expect analysis:possibly-invalid-argument
    recursive_aliases_take_a($c);
}
