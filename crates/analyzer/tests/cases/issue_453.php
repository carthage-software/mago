<?php

declare(strict_types=1);

final class Counter
{
    public static int $total = 0;
    public int $count = 0;

    public function __construct(
        public readonly string $name,
    ) {}

    /** @pure */
    public static function double(int $i): int
    {
        return $i * 2;
    }

    /** @mutation-free */
    public function getCount(): int
    {
        return $this->count;
    }

    public function increment(): int
    {
        return ++$this->count;
    }

    public function run(): void
    {
        call_pure(fn(int $_): string => $this->name);

        /** @mago-expect analysis:invalid-argument */
        call_pure(fn(int $_): int => $this->count);
        /** @mago-expect analysis:invalid-argument */
        call_pure(fn(int $_): int => $this->getCount());
    }
}

final class Noisy
{
    public function __construct()
    {
        echo 'created';
    }

    public function __toString(): string
    {
        echo 'printed';

        return 'noisy';
    }
}

/** @param pure-callable(int): mixed $f */
function call_pure(callable $f): void
{
    $f(1);
}

/** @param pure-callable(Counter): mixed $f */
function call_pure_on_object(callable $f): void
{
    $f(new Counter('a'));
}

/** @param pure-callable(list<Counter>): mixed $f */
function call_pure_on_list(callable $f): void
{
    $f([new Counter('a')]);
}

/** @param Closure(int): int $f */
function call_any(Closure $f): void
{
    $f(1);
}

function impure(int $i): int
{
    echo $i;

    return $i;
}

/** @pure */
function pure(int $i): int
{
    return $i;
}

/**
 * @template-covariant T
 */
final readonly class Decoder
{
    /**
     * @param pure-Closure(mixed): (array{type: 'success', value: T}|array{type: 'error', error: string}) $decode
     */
    public function __construct(
        public Closure $decode,
    ) {}

    /**
     * @template V
     *
     * @param V $value
     *
     * @return Decoder<V>
     */
    public static function succeed(mixed $value): self
    {
        return new self(fn(mixed $_): array => ['type' => 'success', 'value' => $value]);
    }

    /**
     * @return Decoder<never>
     */
    public static function fail(string $error): self
    {
        return new self(static function (mixed $_) use ($error): array {
            return ['type' => 'error', 'error' => $error];
        });
    }
}

/**
 * @param pure-callable(int): int $pure
 * @param callable(int): int $any
 * @param array<string, int> $ages
 */
function accepts(callable $pure, callable $any, array $ages, string $text, Noisy $noisy): void
{
    call_pure(fn(int $i): int => $i + 1);
    call_pure(fn(int $i): string => "{$i} " . strtoupper($text));
    call_pure(fn(int $i): int => pure($i) + Counter::double($i));
    call_pure(fn(int $i): int => $pure($i));
    call_pure(fn(int $i): int => $ages[(string) $i] ?? 0);
    call_pure(fn(int $i): Counter => new Counter("counter {$i}"));
    call_pure(
        /** @throws InvalidArgumentException */
        fn(int $i): int => $i > 0 ? $i : throw new InvalidArgumentException('negative'),
    );
    call_pure(fn(int $i): array => array_map(fn(int $age): int => $age + $i, $ages));
    call_pure(fn(int $i): int => $i |> pure(...) |> abs(...));
    call_pure(fn(int $i): Closure => fn(): int => impure($i));
    call_pure(fn(int $i): int => preg_match('/a+/', $text, $matches) ? $i : 0);
    call_pure(static function (int $i) use ($ages): array {
        $result = ['first' => $i];
        foreach ($ages as $name => $age) {
            $result[$name] = $age;
            $i++;
        }

        [$a, $b] = [$i, 2];
        usort($ages, fn(int $x, int $y): int => $x <=> $y);
        unset($result['first']);

        return [$result, $a, $b, $ages];
    });
    call_pure_on_object(fn(Counter $counter): int => $counter->count);
    call_pure_on_object(fn(Counter $counter): int => $counter->getCount());
    call_pure_on_list(function (array $counters): array {
        $names = [];
        foreach ($counters as $counter) {
            $names[] = $counter->name;
        }

        return $names;
    });

    $stored = fn(int $i): int => $i;
    call_pure($stored);
    call_any($stored);
}

/**
 * @param callable(int): int $any
 * @param array<string, int> $ages
 */
function rejects(callable $any, array $ages, string $text, Noisy $noisy, Counter $counter): void
{
    $total = 0;

    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $i): int => impure($i));
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $i): int => $any($i));
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $_): int => time());
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $_): string => "{$noisy}");
    /**
     * @mago-expect analysis:invalid-argument
     * @mago-expect analysis:implicit-to-string-cast
     */
    call_pure(fn(int $_): string => $text . $noisy);
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $_): Noisy => new Noisy());
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $i): int => Counter::$total + $i);
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $i): int => $counter->count = $i);
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $_): int => $counter->increment());
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $_): int => $counter->count);
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $_): mixed => $_GET['page'] ?? null);
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $_): array => array_map(impure(...), $ages));
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $i): int => $i |> impure(...));
    /** @mago-expect analysis:invalid-argument */
    call_pure(fn(int $i): int => print $i);
    /** @mago-expect analysis:invalid-argument */
    call_pure(function (int $i): int {
        echo $i;

        return $i;
    });
    /** @mago-expect analysis:invalid-argument */
    call_pure(function (int $i): int {
        static $calls = 0;
        $calls++;

        return $i + $calls;
    });
    /** @mago-expect analysis:invalid-argument */
    call_pure(function (int $i) use (&$total): int {
        $total += $i;

        return $total;
    });
}
