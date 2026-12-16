<?php

declare(strict_types=1);

class LiteralNode {}

final class LiteralArrayNode extends LiteralNode
{
    public function children(): int
    {
        return 1;
    }
}

final class LiteralScalarNode extends LiteralNode
{
    public function leaves(): int
    {
        return 1;
    }
}

/**
 * @template T of 'array'|'scalar' = 'array'
 */
final class LiteralTree
{
    /**
     * @param T $type
     */
    public function __construct(
        private string $type = 'array',
    ) {}

    /**
     * @return (T is 'array' ? LiteralArrayNode : LiteralScalarNode)
     */
    public function root(): LiteralNode
    {
        return $this->type === 'array' ? new LiteralArrayNode() : new LiteralScalarNode();
    }
}

/**
 * @template T
 */
final class LiteralPlain
{
    /**
     * @param T $value
     */
    public function __construct(
        public mixed $value,
    ) {}
}

/**
 * @param 'a' $a
 */
function literal_needs_a(string $a): void
{
    echo $a;
}

function literal_test(): int
{
    $plain = new LiteralPlain('x');
    $plain->value = 'y';
    // @mago-expect analysis:possibly-invalid-argument
    literal_needs_a($plain->value);

    return (new LiteralTree('scalar'))->root()->leaves() + (new LiteralTree())->root()->children();
}
