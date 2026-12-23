<?php

declare(strict_types=1);

/**
 * @method list<($value is static ? int : string)> nest(mixed $value)
 */
class ThisIsStaticConditional
{
    /**
     * @param list<mixed> $arguments
     */
    public function __call(string $name, array $arguments): mixed
    {
        return [$name, $arguments];
    }

    /**
     * @return ($value is static ? int : string)
     */
    public function pick(mixed $value): int|string
    {
        return $value instanceof static ? 1 : 'a';
    }

    public function pickThis(): int
    {
        return $this->pick($this);
    }

    /**
     * @return list<int>
     */
    public function nestThis(): array
    {
        return $this->nest($this);
    }

    public function pickOther(): int
    {
        // @mago-expect analysis:invalid-return-statement
        return $this->pick(new ThisIsStaticConditional());
    }
}
