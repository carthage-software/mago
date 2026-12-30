<?php

declare(strict_types=1);

final class ConstructorEndingInNeverCall
{
    private int $a;

    /**
     * @throws RuntimeException
     */
    public function __construct(bool $b)
    {
        if ($b) {
            $this->a = 1;
            return;
        }

        $this->fail();
    }

    /**
     * @throws RuntimeException
     */
    private function fail(): never
    {
        throw new RuntimeException();
    }

    public function get(): int
    {
        return $this->a;
    }
}

final class ConstructorEndingInThrow
{
    private int $a;

    /**
     * @throws RuntimeException
     */
    public function __construct(bool $b)
    {
        if (!$b) {
            throw new RuntimeException();
        }

        $this->a = 1;
    }

    public function get(): int
    {
        return $this->a;
    }
}

final class ConstructorReturningEarlyWithoutInit
{
    private int $a;

    /**
     * @throws RuntimeException
     */
    public function __construct(bool $b)
    {
        if ($b) {
            // @mago-expect analysis:uninitialized-property
            return;
        }

        $this->a = 1;
        $this->fail();
    }

    /**
     * @throws RuntimeException
     */
    private function fail(): never
    {
        throw new RuntimeException();
    }

    public function get(): int
    {
        return $this->a;
    }
}

final class ConstructorFallingThroughWithoutInit
{
    // @mago-expect analysis:uninitialized-property
    private int $a;

    public function __construct(bool $b)
    {
        if ($b) {
            $this->a = 1;
            return;
        }
    }

    public function get(): int
    {
        return $this->a;
    }
}
