<?php

declare(strict_types=1);

namespace Mago\Sdk\Internal\Syntax;

use Mago\Sdk\Syntax\CallArgument;
use Mago\Sdk\Syntax\Node;
use Mago\Sdk\Syntax\NodeKind;
use Mago\Sdk\Syntax\SourceFile;

use function count;
use function in_array;
use function str_starts_with;

/**
 * Reads and selects the arguments of the call and attribute views.
 *
 * @internal
 * @mago-expect lint:cyclomatic-complexity
 */
final class CallArguments
{
    /**
     * Reads an `ArgumentList` or a `PartialArgumentList`. Placeholders carry no value and are left out.
     *
     * @return list<CallArgument>
     */
    public static function fromList(SourceFile $source, Node $list): array
    {
        $arguments = [];
        foreach ($source->getChildren($list) as $argument) {
            $variant = $source->getChildren($argument)[0] ?? null;
            $named = $variant?->kind === NodeKind::NamedArgument;
            if ($variant === null || !$named && $variant->kind !== NodeKind::PositionalArgument) {
                continue;
            }

            $parts = $source->getChildren($variant);
            $value = $parts[$named ? 1 : 0] ?? null;
            if ($value === null) {
                continue;
            }

            $arguments[] = new CallArgument(
                count($arguments),
                $argument,
                self::unwrapExpression($source, $value),
                $named ? $source->getText($parts[0]) : null,
                str_starts_with($source->getText($variant), '...'),
            );
        }

        return $arguments;
    }

    /**
     * Returns the argument at `$index` when it is positional, otherwise the first one named in `$names`.
     *
     * @param list<CallArgument> $arguments
     * @param array<array-key, string> $names
     */
    public static function find(array $arguments, int $index, array $names): ?CallArgument
    {
        $argument = $arguments[$index] ?? null;
        if ($argument !== null && $argument->name === null) {
            return $argument;
        }

        foreach ($arguments as $candidate) {
            if ($candidate->name !== null && in_array($candidate->name, $names, true)) {
                return $candidate;
            }
        }

        return null;
    }

    private static function unwrapExpression(SourceFile $source, Node $node): Node
    {
        while ($node->kind === NodeKind::Expression) {
            $next = $source->getChildren($node)[0] ?? null;
            if ($next === null) {
                break;
            }
            $node = $next;
        }

        return $node;
    }
}
