export const regions = ["All groups", "Online", "Asia", "Africa", "North America"] as const;
export type Region = (typeof regions)[number];

export type Chapter = {
    slug: string;
    name: string;
    area: Exclude<Region, "All groups">;
    location: string;
    coords?: [number, number]; // longitude, latitude. Regional groups use representative points.
    description: string;
    icon: string;
    aliases?: string;
};

export const chapters: Chapter[] = [
    {
        slug: "online", name: "Online", area: "Online", location: "Worldwide",
        icon: "Globe and cursor", aliases: "virtual international remote global",
        description: "Meet online from any time zone. Run your first Blyx program in the playground and share your changes with the group.",
    },
    {
        slug: "chennai", name: "Chennai", area: "Asia", location: "Tamil Nadu, India", coords: [80.27, 13.08],
        icon: "Chennai Lighthouse", aliases: "madras",
        description: "Learn with a small sensor project. Turn a few temperature readings into a working Blyx program, then try a larger dataset.",
    },
    {
        slug: "kathmandu", name: "Kathmandu", area: "Asia", location: "Kathmandu Valley, Nepal", coords: [85.32, 27.72],
        icon: "Boudhanath Stupa",
        description: "Start with a shared online workshop, compare solutions to a short coding exercise and help plan a local meetup in the Valley.",
    },
    {
        slug: "africa", name: "Africa", area: "Africa", location: "Across Africa", coords: [20, 4],
        icon: "Connected map of Africa", aliases: "regional",
        description: "Connect across the continent. Build small tools that run offline, exchange project ideas and help other learners get started.",
    },
    {
        slug: "bengaluru", name: "Bengaluru", area: "Asia", location: "Karnataka, India", coords: [77.59, 12.97],
        icon: "Vidhana Soudha", aliases: "bangalore",
        description: "Explore the compiler with other developers. Take a numerical example from source to a native executable and measure it.",
    },
    {
        slug: "bhubaneswar", name: "Bhubaneswar", area: "Asia", location: "Odisha, India", coords: [85.82, 20.30],
        icon: "Mukteswar Temple", aliases: "orissa",
        description: "Practice functions and loops with short programming puzzles. Write tests and turn a solution into a reusable example.",
    },
    {
        slug: "china", name: "China", area: "Asia", location: "Across China", coords: [104.2, 35.86],
        icon: "Great Wall of China", aliases: "regional",
        description: "Explore vectors and numerical computing. Implement a similarity score and compare the result with a hand calculation.",
    },
    {
        slug: "coimbatore", name: "Coimbatore", area: "Asia", location: "Tamil Nadu, India", coords: [76.96, 11.02],
        icon: "Cotton and thread", aliases: "kovai",
        description: "Use sample machine readings to learn data processing. Count sudden changes and catch gaps in a sequence.",
    },
    {
        slug: "delhi-ncr", name: "Delhi NCR", area: "Asia", location: "National Capital Region, India", coords: [77.21, 28.61],
        icon: "Lotus Temple", aliases: "new delhi gurgaon gurugram noida",
        description: "Build a command-line tool with other learners. Start with one input, handle a bad value and share a reproducible test.",
    },
    {
        slug: "hyderabad", name: "Hyderabad", area: "Asia", location: "Telangana, India", coords: [78.49, 17.38],
        icon: "Charminar",
        description: "Try a first machine learning project with BlyxTorch. Train a small model and examine how its predictions change.",
    },
    {
        slug: "kochi", name: "Kochi", area: "Asia", location: "Kerala, India", coords: [76.27, 9.93],
        icon: "Fort Kochi fishing net", aliases: "cochin",
        description: "Turn a playground experiment into an open-source contribution. Reproduce a bug or improve an example for beginners.",
    },
    {
        slug: "kolkata", name: "Kolkata", area: "Asia", location: "West Bengal, India", coords: [88.36, 22.57],
        icon: "Howrah Bridge", aliases: "calcutta",
        description: "Learn algorithms by tracing them on paper and in Blyx. Swap solutions and compare the number of steps they take.",
    },
    {
        slug: "mumbai", name: "Mumbai", area: "Asia", location: "Maharashtra, India", coords: [72.88, 19.08],
        icon: "Gateway of India", aliases: "bombay",
        description: "Practice time-series analysis on sample data. Calculate a moving average and see how one outlier affects it.",
    },
    {
        slug: "new-york", name: "New York", area: "North America", location: "New York, USA", coords: [-74.006, 40.71],
        icon: "Statue of Liberty", aliases: "nyc us usa united states america",
        description: "Experiment with small, reproducible benchmarks. Compare two implementations, verify the output and discuss what the timings mean.",
    },
    {
        slug: "pokhara", name: "Pokhara", area: "Asia", location: "Gandaki, Nepal", coords: [83.99, 28.21],
        icon: "Machhapuchhre and Phewa Lake",
        description: "Learn with a sample trail profile. Calculate elevation gain, find the steepest stretch and check the result with a partner.",
    },
    {
        slug: "pune", name: "Pune", area: "Asia", location: "Maharashtra, India", coords: [73.86, 18.52],
        icon: "Shaniwar Wada",
        description: "Build a small package from a useful function. Explore tests, documentation and how other developers can use it.",
    },
    {
        slug: "sri-lanka", name: "Sri Lanka", area: "Asia", location: "Across Sri Lanka", coords: [80.77, 7.87],
        icon: "Sigiriya", aliases: "regional colombo",
        description: "Work through a weather dataset together. Check missing observations and use Blyx to summarize rainfall by week.",
    },
];

export const findChapter = (slug: unknown) => chapters.find(chapter => chapter.slug === slug);
export const roles = ["Learn and build", "Mentor learners", "Give a talk", "Help organize"] as const;
export const levels = ["New to programming", "New to Blyx", "Tried Blyx", "Building with Blyx"] as const;
export const formats = ["Online", "In person", "Either"] as const;
