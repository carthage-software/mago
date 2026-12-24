<?php

declare(strict_types=1);

final class ReadFailed extends RuntimeException {}

final class WriteRejected extends InvalidArgumentException {}

final class Plain
{
    public int $n {
        // @mago-expect analysis:unhandled-thrown-type
        get => throw new ReadFailed();
    }
}

final class Guarded
{
    public int $n = 0 {
        /** @throws ReadFailed */
        get => $this->n > 0 ? $this->n : throw new ReadFailed();
        /** @throws WriteRejected */
        set {
            if ($value < 0 || $this->n === $value) {
                throw new WriteRejected();
            }

            $this->n = $value;
        }
    }

    /**
     * @mago-expect analysis:unhandled-thrown-type
     */
    public function inner(): int
    {
        return $this->n;
    }
}

final class Lazy
{
    public ?int $n = null {
        get {
            if ($this->n === null) {
                $this->n = 1;
            }

            return $this->n;
        }
        /** @throws WriteRejected */
        set {
            if ($value === null) {
                throw new WriteRejected();
            }

            $this->n = $value;
        }
    }
}

/**
 * @mago-expect analysis:unhandled-thrown-type
 */
function read_undeclared(Guarded $guarded): int
{
    return $guarded->n;
}

/**
 * @mago-expect analysis:unhandled-thrown-type
 */
function write_undeclared(Guarded $guarded): void
{
    $guarded->n = 1;
}

/**
 * @throws ReadFailed
 */
function read_declared(Guarded $guarded): int
{
    return $guarded->n;
}

/**
 * @throws WriteRejected
 */
function write_declared(Guarded $guarded): void
{
    $guarded->n = 1;
}

/**
 * @throws WriteRejected
 *
 * @mago-expect analysis:unhandled-thrown-type
 */
function read_after_write(Guarded $guarded): int
{
    $guarded->n = 1;

    return $guarded->n;
}

/**
 * @mago-expect analysis:unhandled-thrown-type
 */
function isset_undeclared(Guarded $guarded): bool
{
    return isset($guarded->n);
}

final class Routed
{
    private int $h = 0 {
        /** @throws ReadFailed */
        get => $this->h > 0 ? $this->h : throw new ReadFailed();
    }

    public function __get(string $name): int
    {
        return 1;
    }
}

function read_routed_twice(Routed $routed): int
{
    $a = $routed->h;

    return $a + $routed->h;
}

function isset_routed(Routed $routed): int
{
    return isset($routed->h) ? $routed->h : 0;
}
