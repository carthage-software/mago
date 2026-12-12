<?php

declare(strict_types=1);

namespace Mago\Sdk\Syntax;

use Mago\Sdk\Exception\InvalidArgumentException;
use Mago\Sdk\Internal\Syntax\CallArguments;

/**
 * A structured view over one attribute, such as `Route('/users', name: 'users')` in `#[Route('/users', name: 'users')]`.
 *
 * @api
 */
final class AttributeExpression
{
    /** @var list<CallArgument> */
    public readonly array $arguments;

    /**
     * @param list<CallArgument> $arguments
     */
    private function __construct(
        public readonly Node $node,
        public readonly Node $name,
        array $arguments,
    ) {
        $this->arguments = $arguments;
    }

    public static function fromNode(SourceFile $source, Node $node): self
    {
        if ($node->kind !== NodeKind::Attribute) {
            throw new InvalidArgumentException('An attribute view requires an attribute node.');
        }

        $children = $source->getChildren($node);
        $name = $children[0] ?? throw new InvalidArgumentException('An attribute node has no name.');
        $argumentList = $children[1] ?? null;

        return new self($node, $name, $argumentList === null ? [] : CallArguments::fromList($source, $argumentList));
    }

    /**
     * Returns the argument at `$index` when it is positional, otherwise the first one named in `$names`.
     */
    public function getArgument(int $index, string ...$names): ?CallArgument
    {
        return CallArguments::find($this->arguments, $index, $names);
    }
}
