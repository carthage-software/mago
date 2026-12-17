<?php

declare(strict_types=1);

trait LabelDescriber
{
    public function describe(): string
    {
        if (!method_exists($this, 'label')) {
            return '';
        }

        /** @var string */
        return $this->label();
    }
}

abstract class LabelDescriberBase
{
    use LabelDescriber;
}

final class LabelDescriberChild extends LabelDescriberBase
{
    protected function label(): string
    {
        return 'child';
    }
}

final class LabelDescriberUser
{
    use LabelDescriber;

    private function label(): string
    {
        return 'user';
    }
}

final class LabelDescriberPrivateChild extends LabelDescriberBase
{
    // @mago-expect analysis:unused-method
    private function label(): string
    {
        return 'private child';
    }
}
