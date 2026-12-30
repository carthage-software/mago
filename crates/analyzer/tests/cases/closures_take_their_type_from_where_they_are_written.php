<?php

declare(strict_types=1);

namespace ClosuresTakeTheirTypeFromWhereTheyAreWritten;

use Closure;
use Generator;

/** @template T */
final class Box
{
    /** @param T $value */
    public function __construct(
        public mixed $value,
    ) {}
}

/** @template T */
final class Handler
{
    /** @var Closure(T): string */
    public Closure $handle;

    /** @param T $value */
    public function __construct(
        public mixed $value,
    ) {
        $this->handle = static fn($_) => 'a';
    }
}

final class Registry
{
    /** @var Closure(): Box<int|string> */
    public static Closure $shared;

    /** @var Closure(): Box<int|string> */
    public Closure $make;

    /** @var array<string, Closure(): Box<int|string>> */
    public array $makers = [];

    /** @var list<Closure(int): string> */
    public array $formatters = [];

    /** @var array{format: array{number: Closure(int): string, text: Closure(string): string}} */
    public array $nested;

    /** @var (Closure(): Box<int|string>)|null */
    public null|Closure $lazy = null;

    public function __construct(bool $lazy)
    {
        self::$shared = static fn(): Box => new Box(1);
        $this->make = static fn(): Box => new Box(1);
        $this->makers['a'] = static fn(): Box => new Box(1);
        $this->makers = ['b' => static fn(): Box => new Box(1)];
        $this->lazy = $lazy ? static fn(): Box => new Box(1) : null;
        $this->lazy ??= static function (): Box {
            return new Box(1);
        };

        $this->formatters[] = static function ($number) {
            \Mago\confirm($number, 'int');

            return (string) $number;
        };

        $this->nested = ['format' => [
            'number' => static function ($number) {
                \Mago\confirm($number, 'int');

                return (string) $number;
            },
            'text' => static function ($text) {
                \Mago\confirm($text, 'string');

                return $text;
            },
        ]];

        $this->nested['format']['text'] = static function ($text) {
            \Mago\confirm($text, 'string');

            return $text;
        };
    }

    public function reject(): void
    {
        $this->make = static fn(): Box => new Box(1.5); // @mago-expect analysis:invalid-property-assignment-value

        $box = new Box(1);
        $this->make = static fn(): Box => $box; // @mago-expect analysis:invalid-property-assignment-value
    }
}

/** @param Handler<int> $handler */
function replace(Handler $handler): void
{
    $handler->handle = static function ($value) {
        \Mago\confirm($value, 'int');

        return (string) $value;
    };
}

/** @return Closure(int): (Closure(): Box<int|string>) */
function nested(): Closure
{
    return static fn(int $value): Closure => static fn(): Box => new Box($value);
}

/** @return array{make: Closure(): Box<int|string>, format: Closure(int): string} */
function shape(): array
{
    return [
        'make' => static fn(): Box => new Box(1),
        'format' => static function ($number) {
            \Mago\confirm($number, 'int');

            return (string) $number;
        },
    ];
}

/** @return (Closure(int): string)|null */
function maybe(bool $some): null|Closure
{
    return $some
        ? static function ($number) {
            \Mago\confirm($number, 'int');

            return (string) $number;
        }
        : null;
}

/** @return Generator<string, Closure(int): string, mixed, void> */
function formatters(): Generator
{
    yield 'a' => static function ($number) {
        \Mago\confirm($number, 'int');

        return (string) $number;
    };
}

/** @return iterable<int, Closure(int): string> */
function more_formatters(): iterable
{
    yield static function ($number) {
        \Mago\confirm($number, 'int');

        return (string) $number;
    };
}

function documented(): void
{
    /** @var Closure(int): string $format */
    $format = static function ($number) {
        \Mago\confirm($number, 'int');

        return (string) $number;
    };

    /** @var Closure(): Box<int|string> $make */
    $make = static fn(): Box => new Box(1);

    /** @var list<Box<int|string>> $boxes */
    $boxes = [new Box(1)];

    /** @mago-expect analysis:redundant-docblock-type */
    /** @var Box<int> $box */
    $box = new Box(1);

    \Mago\confirm($boxes[0] ?? $box, 'ClosuresTakeTheirTypeFromWhereTheyAreWritten\Box<int>|ClosuresTakeTheirTypeFromWhereTheyAreWritten\Box<int|string>');

    echo $format(1);
    echo $make()->value;
}
