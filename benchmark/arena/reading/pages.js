// A discussion comes in pages of 20 posts.
export const PER_PAGE = 20;
export const pageCount = (posts) => Math.max(1, Math.ceil(posts.length / PER_PAGE));
export const pagePosts = (posts, page) => posts.slice((page - 1) * PER_PAGE, page * PER_PAGE);
export const pageOfPost = (posts, n) => Math.floor(posts.findIndex((post) => post.n === n) / PER_PAGE) + 1;
