<?php

declare(strict_types=1);

trait Issue3132Labels
{
    public function describe(): string
    {
        if (!method_exists($this, 'label')) {
            return '';
        }

        return $this->label();
    }
}

abstract class Issue3132Root
{
    public static function make(): string
    {
        if (!method_exists(static::class, 'build')) {
            return '';
        }

        return static::build();
    }
}

abstract class Issue3132Base extends Issue3132Root
{
    use Issue3132Labels;

    public function resolveField(mixed ...$arguments): mixed
    {
        if (!method_exists($this, 'resolve')) {
            throw new LogicException('Missing resolve().');
        }

        return $this->resolve(...$arguments);
    }

    public function other(): void
    {
        $object = new class {
            public function go(): void
            {
                if (method_exists($this, 'nested')) {
                    $this->nested();
                }
            }
        };

        $object->go();
    }
}
