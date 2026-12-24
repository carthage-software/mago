<?php

declare(strict_types=1);

final class FinallyInitializesOnReturn
{
    public string $value;

    public function __construct(bool $early)
    {
        try {
            if ($early) {
                return;
            }
        } finally {
            $this->init();
        }
    }

    private function init(): void
    {
        $this->value = 'x';
    }
}

final class FinallyInitializesOnCatchReturn
{
    public string $value;

    public function __construct()
    {
        try {
            $this->risky();
        } catch (Exception) {
            return;
        } finally {
            $this->init();
        }
    }

    /**
     * @throws Exception
     */
    private function risky(): void
    {
        throw new Exception();
    }

    private function init(): void
    {
        $this->value = 'x';
    }
}

final class OuterFinallyInitializesOnReturn
{
    public string $value;

    public function __construct(bool $early)
    {
        try {
            try {
                if ($early) {
                    return;
                }
            } finally {
                echo 'inner';
            }
        } finally {
            $this->init();
        }
    }

    private function init(): void
    {
        $this->value = 'x';
    }
}

final class FinallyInitializesWithoutReturn
{
    public string $value;

    public function __construct()
    {
        try {
            echo 'x';
        } finally {
            $this->init();
        }
    }

    private function init(): void
    {
        $this->value = 'x';
    }
}

final class FinallyDoesNotInitialize
{
    public string $value;

    public function __construct(bool $early)
    {
        try {
            if ($early) {
                return; // @mago-expect analysis:uninitialized-property
            }
        } finally {
            echo 'done';
        }

        $this->value = 'x';
    }
}
