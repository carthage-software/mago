<?php

declare(strict_types=1);

final class ConstructorReturnAfterInit
{
    public string $value;

    public function __construct(bool $early)
    {
        $this->init();
        if ($early) {
            return;
        }

        echo $this->value;
    }

    private function init(): void
    {
        $this->value = 'x';
    }
}

final class ConstructorReturnBeforeInit
{
    public string $value;

    public function __construct(bool $early)
    {
        if ($early) {
            return; // @mago-expect analysis:uninitialized-property
        }

        $this->init();
    }

    private function init(): void
    {
        $this->value = 'x';
    }
}
