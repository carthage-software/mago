<?php

declare(strict_types=1);

trait Listed
{
    public const NAME = self::class;
    public const MAP = [self::class => 1];
    // @mago-expect analysis:non-existent-class-constant
    public const KEYED = [self::SLUG => 1];

    public function is_page(): bool
    {
        return self::NAME === Page::class;
    }
}

class Page
{
    use Listed;

    public const SLUG = 'page';
}

final class SubPage extends Page {}

final class Post
{
    use Listed;

    public const NAME = self::class;
    public const SLUG = 'post';
}

function reads(): void
{
    \Mago\confirm(Page::NAME, "class-string('Page')");
    \Mago\confirm(SubPage::NAME, "class-string('Page')");
    \Mago\confirm(Post::NAME, "class-string('Post')");
    \Mago\confirm(Page::MAP[Page::class], 'int(1)');
    \Mago\confirm(Page::KEYED['page'], 'int(1)');
    \Mago\confirm(SubPage::KEYED['page'], 'int(1)');
}

final class Reader
{
    /** @var Page::NAME */
    public string $name = Page::NAME;

    /** @return Page::NAME */
    public function name(): string
    {
        \Mago\confirm(Page::NAME, "class-string('Page')");
        \Mago\confirm($this->name, "class-string('Page')");

        return Page::class;
    }
}
